# The network language

A network is described in a `.boo` file: its neurons, where they are, how they connect, how their synapses learn,
and the neuromodulators they share. These pages explain the language and the model behind it, with the equations the
engine computes. The reference pages list every key with its units and default.

The editor helps as you type: it completes keys and values, and hovering over a key shows its full help.

What a network file doesn't say: the input the network gets (stimuli and background noise are in an inputs file, except
[what neurons always get](#neurons-that-are-active-at-rest)), how long it runs, what is recorded, and the random seed. Those are set on the Inputs and Run pages, or on the command line.

Pages:

1. [The network language](README.md): the syntax, how a network is put together, and connections
2. [Neurons](neurons.md): the neuron model and its equations
3. [Synapses and learning](synapses.md): synapses, the learning rules and their equations
4. [Neuromodulation](neuromodulation.md): modulators, receptors and three-factor learning
5. [Chart layouts](chart-layouts.md): view files, which set up the Run page's charts for a network and input file
6. Reference, every record and key, generated from the schema:
   [the network and placement](reference-network.md) ·
   [neuron settings](reference-neuron-settings.md) ·
   [synapses, connections and learning](reference-synapses.md)

## A first example

Two populations, excitatory and inhibitory, wired at random, with learning on the excitatory synapses:

```
// A small balanced network.
(
neuron_types=[
    (name=exc, threshold=10 mV, decay_time=20 ms, refractory_period=2 ms, resting_potential=-10 mV),
    (name=inh, inhibitory=true, threshold=10 mV, decay_time=10 ms, refractory_period=1 ms, resting_potential=-10 mV),
],
synapse_types=[
    (name=ee, weight=0.2, learning=stdp, limits=(min=0, max=1.8)),
    (name=ei, weight=0.5),
    (name=ie, weight=6),
],
populations=[
    (name=exc, type=exc, count=800, random=(box=(corner=[0, 0, 0], size=[500, 500, 500]))),
    (name=inh, type=inh, count=200, random=(box=(corner=[0, 0, 0], size=[500, 500, 500])), seed=2),
],
connections=[
    (from=exc, to=exc, pattern=random, probability=0.1, type=ee),
    (from=exc, to=inh, pattern=random, probability=0.1, type=ei),
    (from=inh, to=exc, pattern=random, probability=0.1, type=ie),
],
learning_rules=[
    (name=stdp, rule=stdp_hard, potentiation=0.02, potentiation_time=20 ms, depression=0.012, depression_time=40 ms),
],
)
```

## Describing a network

A network file can say what it is, in Markdown, between two comment lines:

```
// @doc[start]
// # Linked thoughts
//
// The same clusters, with weak links from each cluster *k* to cluster *k*+3: a train of thought.
// @doc[end]
(
neurons=[(name=a, position=[0, 0, 0])],
)
```

The app shows it when you choose a network. Without such a block, it shows the comment the file opens with.

## Several networks in a project

A project can hold several networks, to compare on the same inputs. List them in `project.toml`, instead of
`network = "…"`:

```toml
networks = ["network.boo", "network-linked.boo", "variants/facilitating.boo"]
selected_network = "network.boo"
```

- **Opening the project** lists them with their descriptions. The one you used last on this computer is chosen
  already; the first time, it's `selected_network` (by default, the first in the list).
- **On the Run page**, **Network** switches to another one. It stops the run, and builds the network with the same
  input file, seed and run settings.
- **Every network should work with every input file** the project lists. Inputs and chart layouts pick neurons by
  name, so keep the names of populations and sets the same. A network that needs its own inputs belongs in its own
  project.
- **Each network is a file of its own**: changing one doesn't change the others. Edits you haven't saved are kept
  when you switch, and Save writes the networks you changed.
- **Chart layouts** can differ by network: see [Chart layouts](chart-layouts.md).

## Syntax

A file is one **record**: `(key=value, key=value, …)`. A value is a number (with or without a unit), a word, a
record, a **list** `[value, value, …]`, or a call such as `uniform(0, 2)`. A trailing comma is allowed. Comments are
`// to the end of the line` or `/* between these */`. Spaces and line breaks don't matter.

### Numbers and units

A quantity may carry a unit. Without one it is in the base unit (the first one listed below). `u` and `μ` may be
written for `µ`.

| Quantity | Base unit | Also accepted |
| --- | --- | --- |
| potential | mV | V, µV, nV |
| time | ms | h, min, s, µs, ns |
| length | µm | m, cm, mm, nm |
| speed | m/s | cm/s, mm/s, µm/s |
| frequency | Hz | kHz, mHz |
| flux (mV·ms) | µWb | Wb, mWb, nWb |
| angle | rad | deg, ° |

Weights, gains, amplitudes and probabilities are plain numbers.

### Random values

A synapse's `weight` and `equilibrium` can be drawn for each synapse: `uniform(low, high)` or `normal(mean, sd)`.
Random draws come from the run's seed, so the same seed always builds the same network, on any number of shards or
machines.

### Points

Positions are in µm: `[x, y, z]`, cylindrical `(r=…, phi=…, z=…)`, or spherical `(r=…, theta=…, phi=…)` with
$\theta$ measured from the $+z$ axis. Any length unit may be used: `[0, 0, 1 mm]`.

### Naming neurons

Wherever neurons are expected (`from`, `to`, a set's `members`), you may write:

- a population's name, for all its neurons; a population `exc` has neurons `exc-0`, `exc-1`, …
- a set's name;
- a neuron's name;
- a range of names: `input-1{1:7:3}` is `input-11`, `input-14` and `input-17` (start:end:step, end included), and
  `inhib-{1,3,5}` is `inhib-1`, `inhib-3` and `inhib-5`;
- or a list of any of these: `[exc, gate]`.

## How a network is put together

The top-level record has these lists, all optional except that there must be at least one neuron:

| Key | What it holds |
| --- | --- |
| `neuron_types` | Named sets of neuron settings |
| `synapse_types` | Named sets of synapse settings |
| `neurons` | Single neurons, each with a name and a position |
| `populations` | Groups of neurons of one type, placed together |
| `sets` | Named groups of neurons, mixing populations and single neurons |
| `connections` | Which neurons connect to which, and with what synapses |
| `shape` | What the network has to fit in, such as a tube (a single record, not a list) |
| `learning_rules` | STDP rules, for synapses' `learning` |
| `stickiness` | Functions that protect learned weights from decay |
| `modulators` | Neuromodulators, for neurons' `receptors` and `releases` |
| `nodes` | Other machines the network may run on, for `node=` |

### Types, overrides and defaults

Every neuron setting has a default (listed in [the reference](reference-neuron-settings.md#record-neuronsettings)). A **neuron type** gathers
settings under a name; a neuron or population takes them with `type=` and may override any of them. A type may
start from another with `extends=`. The same holds for **synapse types** and connections. So a setting's value is the
first of: the neuron's (or connection's) own, its type's, the types it extends, the default.

An override replaces the whole key: a connection's `limits=(…)` replaces its type's `limits`, so give every field.

### Placing neurons

A neuron in `neurons` has a `position`. A population is placed by one of:

- `positions=[…]`: listed points, in order (or `[(name=…, at=…), …]` to name the neurons too);
- `random=(box=(corner=…, size=…))` or `random=(ball=(center=…, radius=…))`: `count` neurons uniformly at random,
  drawn from the population's `seed`;
- `grid=(origin=…, spacing=[dx, dy, dz], shape=[nx, ny, nz])`: a regular grid;
- `line=(from=…, to=…)`: `count` neurons evenly along a line, both ends included;
- `ring=(center=…, radius=…, axis=z, start_angle=0)`: `count` neurons evenly around a circle.

Positions matter: they set conduction delays, limit connections with `within`, and set how far modulators reach.

Neurons are numbered in the order written: the `neurons` list first, then each population.

### A shape around the network

`shape` says what the neurons have to be inside of. So far it can be a tube, for example around a smooth line through some points:

```
shape=(tube=(points=[[0, 0, 0], [100, 40, 0], [200, 0, 0]], radius=25 µm)),
```

`radius` can also be a list with a radius for each point: `radius=[10, 25, 15]`. The tube's ends are round, and reach a
radius beyond the first and last point.

Instead of points, a tube can have formulas in double quotes, for `x`, `y` and `z` along its center line and for `radius`.
In them, `s` goes from 0 at one end to 1 at the other, and the result is in µm:

```
shape=(tube=(x="600*s", y="60*sin(2*pi*s)", radius="40*sin(pi*s)^0.3")),
```

This body is 600 µm long, waves once, and narrows toward both ends. What you leave out of `x`, `y` and `z` is 0. The
formulas have the same functions as those of input signals ([tube](reference-network.md#record-tube) lists them), but only
`s` as a variable. A mistake is marked where it is in the formula.

A neuron outside the shape is an error, which gives its name, its coordinates and
how far outside it is. The 3D view draws the shape around the network, with a **Shape** switch.

Connections stay inside the shape as well. Each takes the shortest way there is: a straight line where that fits, and
otherwise around the bend, along the inner wall. So a shape only makes a difference to connections where it bends or
narrows. For those, the length of the way around sets the delay, and it is what `within` limits: adding a shape can change
which neurons connect. The 3D view draws the ways that connections take. Point at one for its length and its delay (in a
network with more than 2,000 connections, click a neuron first: then you can point at its connections).

The shape doesn't move neurons, and modulators spread straight, through its wall.

### A body with muscles

Neurons can be the muscles of a body, such as a worm's. `body` says that there is one, and each muscle has the side
that it pulls on:

```
body=(),
neuron_types=[
    (name=back_muscle, muscle=(side=back)),
    (name=belly_muscle, muscle=(side=belly)),
],
```

At each place along the body, it bends toward the side whose muscles fire more. The [body
chart](chart-layouts.md#body) draws that, and the [3D view](chart-layouts.md#network3d) bends the whole network with
it, with a **Bend** switch, and draws the muscles. `body=()` takes the usual settings;
[body](reference-network.md#record-body) lists them, such as how fast it moves. A muscle can be stronger than others:
`muscle=(side=back, strength=2)`.

Where a muscle is along the body follows from its position: along the network's shape, if it has one, and otherwise
along the longest side of the space that the muscles take up. A body needs muscles on both sides, and muscles need a
body.

### Neurons that feel touch

A neuron can feel a touch on the body, along a stretch of it:

```
(name=touch_neuron, touch=(ahead=200 µm)),
```

It feels from its own place to 200 µm toward the head (where the network's shape starts); `behind` is the same toward the
tail. Switch **Touch** on in the [3D view](chart-layouts.md#network3d) and press the mouse on the body: for as long as you
hold it, the neurons that feel that place get input, 100 random pulses a second of 12 mV each unless their `touch` says
otherwise ([touch](reference-neuron-settings.md#record-touch)).

### Neurons that feel the bend

So far the body is for drawing only, and the simulation is the same with and without it. A neuron can also feel the body
bend, and then the bend acts back on the network:

```
(name=motor_neuron, stretch=[(side=back, strength=1 mV/ms, ahead=200 µm)]),
```

A bend toward the back, between the neuron's own place and 200 µm toward the head, excites it; one toward the belly
inhibits it. `strength` is how fast its potential is pushed when the body bends the most it can. With `fade_time=3 s`, a
bend that stays is felt less and less ([stretch](reference-neuron-settings.md#record-stretch)).

## Neurons that are active at rest

Random input can belong to a neuron instead of an inputs file:

```
(name=busy, background=[(rate=1000 Hz, input=0.3 mV)]),
```

Each neuron of this type gets 0.3 mV about 1,000 times a second, at random times of its own, in every run and whatever
its inputs are. With enough of it the neuron fires at rest, and others can quiet it. It's a list, so a neuron can have
several, also some that inhibit (`input=-0.3 mV`). The Inputs page shows it once the network is built
([background](reference-neuron-settings.md#record-background)).

## Connections

A connection connects `from` neurons to `to` neurons with a **pattern**:

| Pattern | Connects |
| --- | --- |
| `all_to_all` (default) | every sender to every receiver |
| `one_to_one` | the $i$-th sender to the $i$-th receiver; needs as many senders as receivers |
| `fan_in` | each receiver to `count` different senders, chosen at random |
| `random` | each sender–receiver pair, with `probability` |

`within=150 µm` keeps only pairs at most that far apart (inside a [shape](#a-shape-around-the-network), by the way a
connection takes; random patterns then choose among nearby senders only). A
neuron doesn't connect to itself unless `self=true`. A connection also takes every synapse setting, usually from a
synapse type (`type=ee`), and needs a `weight` from one or the other.

```
connections=[
    (from=input, to=exc, pattern=fan_in, count=10, weight=uniform(0.5, 1.5), delay=1 ms),
    (from=exc, to=exc, pattern=random, probability=0.05, within=200 µm, type=ee),
    (from=teacher, to=readout, pattern=one_to_one, weight=8, sign=excitatory),
],
```

The synapses belong to the receiving neurons. Two connections between the same pair make two separate synapses.
