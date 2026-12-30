# Plan: a body in the network

Status: **steps 1, 5 and 6 done** (2026-12-30), the others proposed. The engine parts marked **[engine]** are open: the
questions are with the "Spikes engine performance" session.

## Goal

A network file can describe a body: which neurons are its muscles, how it bends as they pull, and which neurons feel the
bend. The engine then runs the loop *muscles → bend → neurons → muscles*, and the app draws that bend. The first use
is the worm (`snn-worm`), where feeling the bend is what carries a crawling wave along the body.

## Where it stands

| Part | Today |
|---|---|
| Muscles | Ordinary neurons in the worm's network file, 95 of them |
| The bend | Calculated in the app only (`apps/spikes-ui/src/body.ts`), for the `body` chart and the 3D view |
| Which neurons are muscles | Said in the network file (`body`, `muscle`), or in the layout (`back`, `belly`) |
| Feeling the bend | Not possible. Tried in a separate program, outside the app |

What that program showed (`docs/notes.md`, "Sensing the bend", in `snn-worm`): with the sense, the swing near the tail is
0.37 instead of 0.02 when the front is given a rhythm; and with a stronger sense that fades, and steady drive, the worm
makes a rhythm of its own.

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

### 2. The engine works out the bend

The engine keeps the bend and sends it with its frames, and the app draws that. Nothing feels it yet.

- **[engine]** Where it runs: an actor of its own, or something like the modulators' field, which each shard has a copy
  of. The modulators are the closest thing there is: spikes go in, and neurons are affected according to their position,
  after a latency.
- **[engine]** How the muscles' spikes get there at no cost to networks without a body.
- **[engine]** On several shards or machines, news takes at least the lookahead to arrive. Is that short enough beside
  the 80 ms in which the body follows?

`body.ts` stays, for replays (it can work the bend out from recorded spikes) and for networks whose file has no body. A
test keeps the two in agreement.

### 3. Neurons feel it

This adds `stretch` to the language, and the drive to the engine.

- **[engine]** How the drive reaches a neuron. Neurons are updated by events, and the bend changes all the time. The test
  program sent each one a small input every 5 ms. A receptor's `direct_potential` comes close: it is added to the
  potential that the threshold tests, and the engine predicts when that crosses the threshold.
- **[engine]** What that costs, for 18 neurons as in the worm and for thousands.
- **[engine]** Networks with a `time_step`: those with modulators run as if there were none, and the engine says so. The
  same rule would do to begin with.

### 4. The worm uses it

In `snn-worm`, on a branch: the muscles' sides, and the sense for the B neurons (forward crawling only). In the file and
the notes, two things are marked as **assumptions**, not findings: that DB senses more than VB, and that the sense fades.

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

**In the worm's file.** The stretches follow the neurons' fibers ([WormAtlas](https://www.wormatlas.org/mechanosensoryneurons.html)):

| Neuron | Cell body | Feels |
|---|---|---|
| ALM (left, right) | Middle, x = -61 | Ahead of it, almost to the nose |
| AVM | Middle, x = -56 | Ahead of it, to the pharynx |
| PLM (left, right) | Tail, x = 410 | Ahead of it, up to about ALM's cell bodies |
| PVM | Back half, x = 189 | Ahead of it, into the front of the body. **Behind it: see decision 6** |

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
6. **The worm still does what it did:** its touch and smell responses, as in its notes, with the sense on.

To compare with the sense off, a copy of the network file without `stretch` will do at first. A switch in the app can
come later.

## Risks

- **The wave is too long.** In the tests it was about 2.7 body lengths; a crawling worm fits more than one wave into its
  body. A sense that reaches half as far, with a body half as fast, gave about 1.2.
- **The rhythm's pace comes from guessed numbers:** how fast the body follows was chosen for looks. So a realistic pace
  wouldn't be evidence for the wiring.
- **The worm's other responses may change** once the B neurons feel the bend.
- **The engine is being changed at the same time** (the time grid's precision). Steps 2 and 3 should start from `main`
  once that is in.

## Decisions to make

| | Choice | Suggestion |
|---|---|---|
| 1 | Say who is a muscle and who feels the bend **with the neurons' settings**, or in `body` **by the names of sets** (the worm has `dorsal_muscles` already) | The neurons' settings: like the rest of the language, and they work for populations. Sets would be fewer changes to the worm's file |
| 2 | `strength` at **the most the body can bend**, or per unit of **curvature** | At the most: easy to read. Curvature would compare better with measurements |
| 3 | `ahead` in **µm**, or as a **share of the body's length** | µm, as for `within` and positions |
| 4 | Start with **step 1 now**, or wait until the engine questions are answered | Now: it doesn't depend on them |
| 5 | A touch reaches the **nearest cell bodies**, or the neurons whose **stretch of the body** it is on | The stretch: that's how the worm's touch neurons work. By cell bodies, a press on one side would reach one neuron and do nothing |
| 6 | PVM, behind its cell body: feels **nothing**, as in the worm, or **down to the tail** | Down to the tail, marked as an assumption. The tail-touch input files do the same; without it, touching the tail does next to nothing here |
