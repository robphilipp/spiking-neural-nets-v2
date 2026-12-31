<!-- Generated from the schema by `cargo test -p spikes-dna` (crates/spikes-dna/tests/reference.rs): edit crates/spikes-dna/src/schema.rs or record_details.rs, not this file. -->

# Reference: the network and placement

*Part of [the network language](README.md). The other reference pages: [neuron settings](reference-neuron-settings.md) · [synapses, connections and learning](reference-synapses.md).*

The file's top-level record, and what places neurons: single neurons, populations and their placements, sets, neuron types and machines. A key marked *required* must be given; one with no default is off when absent.

## Record: network

*The whole file is this record.*

**Purpose:** the whole description: one record per file, holding lists of everything in the network.

**What it does:** each key is a list of one kind of thing. Types, learning rules, stickiness functions and modulators are defined once by name and referred to elsewhere. Neurons are numbered in the order written: the `neurons` list first, then each population in turn. Sets are read in order, so a set can only include sets above it. A network needs at least one neuron, in `neurons` or `populations`; every other list is optional.

The network file doesn't hold the network's input, how long it runs, what is recorded or the seed: those are set on the Inputs and Run pages (or on the command line).

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `nodes` | list of [node](#record-node) | – | Machines (node agents) the network may run on besides the engine, named so neurons can be pinned to them with `node=`. Which machine each is, is set where the network runs (Settings). |
| `neuron_types` | list of [neuronType](#record-neurontype) | – | Neuron types: every neuron setting, for neurons and populations to use (`type=`) and override. |
| `synapse_types` | list of [synapseType](reference-synapses.md#record-synapsetype) | – | Synapse types: every synapse setting, for connections to use (`type=`) and override. |
| `neurons` | list of [neuron](#record-neuron) | – | Neurons one by one. |
| `populations` | list of [population](#record-population) | – | Populations: many neurons of one type, placed together (named `<name>-0`, `<name>-1`, …). |
| `sets` | list of [set](#record-set) | – | Named sets of neurons, for connections and placement on nodes. |
| `connections` | list of [connection](reference-synapses.md#record-connection) | – | Connections: from some neurons to others, with a pattern and a synapse type. |
| `learning_rules` | list of [learningRule](reference-synapses.md#record-learningrule) | – | Learning rules, referred to by synapses' `learning`. |
| `stickiness` | list of [stickiness](reference-synapses.md#record-stickiness) | – | Weight-stickiness functions, referred to by synapses' `stickiness`. |
| `modulators` | list of [modulator](reference-neuron-settings.md#record-modulator) | – | Neuromodulators (dopamine, acetylcholine, …), referred to by receptors and releases. |
| `shape` | record: [shape](#record-shape) | – | A shape that all neurons have to be inside of, such as a tube around a curved body. |
| `body` | record: [body](#record-body) | – | A body that bends as the network's muscles pull, for drawing it. |
| `wiring` | `by_position`, `by_name` | `by_position` | What seeds each connection's random draws onto each neuron: places in the lists, or names (so adding neurons or connections leaves the rest as they were). |
| `placement` | `by_neuron`, `by_area` | `by_neuron` | How the neurons are divided among threads and machines: one by one, or, for a very large network, by area, so that each machine needs to know only its own part. |
| `time_step` | time (ms) | – | Computes all neurons together, in steps of this length (0.02 ms to 1 ms): much faster for a large network that is active everywhere, and as exact as the step is short. Without it, each event counts at its own time. |
| `defaults` | `v1`, `cortical` | `v1` | Which defaults neurons get for settings they leave out: `v1`, the original simulator's (membrane decay 250 ms, refractory period 20 ms, relative refractoriness 0.08, rise time 2 ms, membrane noise 0.1 mV), or `cortical`, closer to cortical neurons and with nothing implicit (decay 20 ms, refractory period 2 ms, no relative refractoriness, no rise time, no noise). Settings a file gives are used either way. |

## Record: node

*Written as `nodes=[…]` in [network](#record-network).*

**Purpose:** names another machine (a node agent) that part of the network may run on, besides the engine itself (`main`).

**What it does:** neurons, populations and sets can then be pinned to it with `node=<name>`. Only the name is given here; which machine each name means is set in Settings, so the same file works on different clusters. On the engine alone, pins to other nodes are dropped.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `name` | name | *required* | Its name, for `node=`. |

## Record: neuronType

*Written as `neuron_types=[…]` in [network](#record-network). Also takes every key of [neuronSettings](reference-neuron-settings.md#record-neuronsettings). Which keys apply depends on `dynamics`.*

**Purpose:** a named set of neuron settings, so many neurons can share them.

**What it does:** neurons and populations take it with `type=<name>`, and can override any setting. A type can start from another with `extends=<name>`. A setting's value is the first of: the neuron's (or population's) own; its type's; the types that type extends, nearest first; the default. An override replaces the whole key (a neuron's `resonance=(…)` replaces its type's entire `resonance`).

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `name` | name | *required* | Its name, for `type=`. |
| `extends` | name of a neuron type | – | Another neuron type whose settings this one starts from. |

## Record: neuron

*Written as `neurons=[…]` in [network](#record-network). Also takes every key of [neuronSettings](reference-neuron-settings.md#record-neuronsettings). Which keys apply depends on `dynamics`.*

**Purpose:** a single neuron, with its own name and position. Use it for a few special neurons (a gate, a teacher, a readout); use [population](#record-population) for groups.

**What it does:** the neuron takes its settings from its `type`, overridden by any written here. Its name is how connections and sets refer to it. Its position sets conduction delays, `within` limits and how far modulators reach it.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `name` | name | *required* | Its name; connections and sets refer to it. |
| `type` | name of a neuron type | – | Its neuron type. |
| `position` | point | *required* | Where its soma is. |
| `node` | name of a node | – | The machine it runs on (default: placed automatically). |

## Record: population

*Written as `populations=[…]` in [network](#record-network). Also takes every key of [neuronSettings](reference-neuron-settings.md#record-neuronsettings). Which keys apply depends on `dynamics`.*

**Purpose:** many neurons that share settings, placed in one go.

**What it does:** it makes neurons named `<name>-0`, `<name>-1`, …, `<name>-(n−1)` (unless `positions` names them), and its name stands for all of them in connections and sets. It takes one placement: `positions`, `random`, `grid`, `line` or `ring`. `count` gives $n$ for `random`, `line` and `ring`; a grid's size comes from its shape, and listed positions from their number. Like a single neuron, it takes a `type` and can override any neuron setting.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `name` | name | *required* | Its name; its neurons are `<name>-0`, `<name>-1`, … (unless named in `positions`). |
| `type` | name of a neuron type | – | Its neuron type. |
| `count` | number | – | How many neurons (for `random`, `line`, `ring`). |
| `positions` | list of points | – | These points, in order; or `[(name=…, at=…), …]` to name the neurons too. |
| `random` | record: [randomPlacement](#record-randomplacement) | – | At random in a box or a ball. |
| `grid` | record: [grid](#record-grid) | – | On a regular grid. |
| `line` | record: [line](#record-line) | – | Evenly along a line. |
| `ring` | record: [ring](#record-ring) | – | Evenly around a circle. |
| `seed` | number | `1` | Seed for random positions. |
| `node` | name of a node | – | The machine it runs on (default: placed automatically). |

## Record: shape

*Written as `shape=(…)` in [network](#record-network).*

**Purpose:** says what the network has to fit in, such as a curved body.

**What it does:** every neuron has to be inside the shape. One that isn't is an error, with its name, its coordinates and how far outside it is. (Of a population's neurons, the first ten are named and the rest counted.) The 3D view draws the shape around the network. It doesn't move or place neurons.

Each connection takes the shortest way inside the shape: a straight line where that fits, and otherwise around the bend, along the inner wall. That way's length $d$ sets the connection's delay, $\text{delay} + d / v$ (with $v$ the sender's `conduction_speed`), and is what `within` limits. It is at most about half a percent longer than the shortest there is. The 3D view draws the ways they take: point at one for its length and delay.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `tube` | record: [tube](#record-tube) | *required* | A tube around a center line. |

## Record: tube

*Written as `tube=(…)` in [shape](#record-shape).*

**Purpose:** a tube around a line that may bend, with one radius or a changing one.

**What it does:** it is every point $\mathbf p$ within the radius of the center line,

$$
\lVert \mathbf p - \mathbf c(s) \rVert \le R(s) \quad \text{for some } s
$$

- $\mathbf c(s)$: the center line, a smooth curve through `points` (a centripetal Catmull–Rom spline), or $\mathbf c(s) = (x(s), y(s), z(s))$ with the formulas `x`, `y` and `z`
- $R(s)$: `radius`; when it is a list, it changes evenly from each point to the next, and it can be a formula like the others
- $s$: the place along the line; in formulas, from 0 at one end to 1 at the other

So the ends are round, and reach $R$ beyond the first and last point. Where the radius grows fast, as from 0 at an end, the places a little further along reach around it: such an end is blunt, not pointed. (Formulas are looked up at 4,097 places when the file is read, and the tube is made of straight pieces, off by at most a thousandth of its largest radius.)

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `points` | list of points | – | Points of its center line, from one end to the other (at least two). |
| `x` | formula (µm), or a length | `0` | Instead of `points`: x along its center line, a formula of `s`. |
| `y` | formula (µm), or a length | `0` | Instead of `points`: y along its center line, a formula of `s`. |
| `z` | formula (µm), or a length | `0` | Instead of `points`: z along its center line, a formula of `s`. |
| `radius` | length (µm), a list of them, or a formula | *required* | Its radius: one, a list with one for each point, or a formula of `s`. |

## Record: body

*Written as `body=(…)` in [network](#record-network).*

**Purpose:** says how the network's muscles bend a body, such as a worm's, so that the body chart and the 3D view can draw it.

**What it does:** it bends, at each place, toward the side whose [muscles](reference-neuron-settings.md#record-muscle) fire more. Each muscle's pull $p$ is its recent rate in Hz, times its strength:

$$
p \leftarrow p + \frac{s}{\tau_p} \ \text{at each spike},
\qquad
p \leftarrow p\, e^{-\Delta/\tau_p} \ \text{between spikes}
$$

At each place along the body, $P_\text{back}$ and $P_\text{belly}$ are the pulls of each side's muscles near it, averaged. The bend $\kappa$ there follows them:

$$
\tau_f \frac{d\kappa}{dt} = \kappa_\text{max} \tanh\!\left(\frac{P_\text{back} - P_\text{belly}}{D}\right) - \kappa
$$

- $s$: the muscle's `strength`
- $\tau_p$: `pull_time`; $\Delta$: the time since the muscle's last spike
- $\tau_f$: `follow_time`
- $D$: `full_difference`
- $\kappa_\text{max}$: `most_bend`; $\kappa$ is above 0 where it bends toward the back

It's a picture of what the muscles do, not a simulation of a body: it has no weight and nothing to push against. The neurons stay where they are for connections and delays. They only feel the bend if their [stretch](reference-neuron-settings.md#record-stretch) says so; without that, the simulation is the same as without a body.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `pull_time` | time (ms) | `150 ms` | How long a muscle keeps pulling after a spike: the time constant with which its pull fades. |
| `follow_time` | time (ms) | `80 ms` | How long the body takes to follow its muscles (a time constant). |
| `full_difference` | frequency (Hz) | `25 Hz` | How much more one side fires than the other to bend the body about 3/4 of the most it can. |
| `most_bend` | angle (rad) | `11 rad` | The most it bends, over its whole length (a full circle is 2π rad). |

## Record: namedPosition

*Written as an item of `positions=[…]` in [population](#record-population); an item of `points=[…]` in [tube](#record-tube).*

**Purpose:** gives one of a population's neurons its own name, as well as its position.

**What it does:** written as an item of `positions=[(name=…, at=…), …]`, it replaces the usual `<population>-<i>` name, so connections and sets can refer to that neuron directly.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `name` | name | *required* | Its name. |
| `at` | point | *required* | Where it is. |

## Record: randomPlacement

*Written as `random=(…)` in [population](#record-population).*

**Purpose:** places a population's neurons at random, uniformly in a box or a ball.

**What it does:** each of the $n$ neurons (`count`) is placed independently with uniform density over the region. The positions come from the population's `seed` and name only, so they don't change when other parts of the file change, and a different `seed` gives a different layout. Give exactly one of `box` or `ball`.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `box` | record: [box](#record-box) | – | A box. |
| `ball` | record: [ball](#record-ball) | – | A ball. |

## Record: box

*Written as `box=(…)` in [randomPlacement](#record-randomplacement).*

**Purpose:** a rectangular region, for random placement.

**What it does:** a neuron's position is drawn as

$$
\mathbf p = \mathbf c + (u_1 s_x,\; u_2 s_y,\; u_3 s_z), \qquad u_1, u_2, u_3 \sim \mathcal U(0, 1)
$$

- $\mathbf c$: `corner`, the lowest corner
- $s_x, s_y, s_z$: `size`, the box's sides (none negative)
- $u_1, u_2, u_3$: independent uniform random numbers between 0 and 1

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `corner` | point | *required* | Its lowest corner. |
| `size` | point | *required* | Its sides: `[x, y, z]`. |

## Record: ball

*Written as `ball=(…)` in [randomPlacement](#record-randomplacement).*

**Purpose:** a spherical region, for random placement.

**What it does:** neurons are spread uniformly through its volume, the points with

$$
\lVert \mathbf p - \mathbf c \rVert \le R
$$

- $\mathbf p$: a neuron's position
- $\mathbf c$: `center`
- $R$: `radius` (positive)

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `center` | point | *required* | Its center. |
| `radius` | length (µm) | *required* | Its radius. |

## Record: grid

*Written as `grid=(…)` in [population](#record-population).*

**Purpose:** places a population on a regular 3D grid.

**What it does:** it makes $n_x n_y n_z$ neurons, at

$$
\mathbf p_{ijk} = \mathbf o + (i\, d_x,\; j\, d_y,\; k\, d_z),
\qquad 0 \le i < n_x,\; 0 \le j < n_y,\; 0 \le k < n_z
$$

- $\mathbf o$: `origin`, the first neuron's position
- $d_x, d_y, d_z$: `spacing`
- $n_x, n_y, n_z$: `shape`, whole numbers of at least 1

They are numbered with $i$ changing fastest, then $j$, then $k$. No `count`: the shape sets it.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `origin` | point | `[0, 0, 0]` | The first neuron's position. |
| `spacing` | point | *required* | Distance between neighbors along x, y and z: `[dx, dy, dz]`. |
| `shape` | point | *required* | How many along x, y and z: `[nx, ny, nz]`. |

## Record: line

*Written as `line=(…)` in [population](#record-population).*

**Purpose:** places a population evenly along a straight line, both ends included.

**What it does:** with $n$ neurons (`count`),

$$
\mathbf p_i = \mathbf a + \frac{i}{n - 1} (\mathbf b - \mathbf a), \qquad i = 0, 1, \dots, n - 1
$$

- $\mathbf a$: `from`, the first neuron's position
- $\mathbf b$: `to`, the last neuron's position

A single neuron goes at $\mathbf a$.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `from` | point | *required* | The first neuron's position. |
| `to` | point | *required* | The last neuron's position. |

## Record: ring

*Written as `ring=(…)` in [population](#record-population).*

**Purpose:** places a population evenly around a circle.

**What it does:** with $n$ neurons (`count`), neuron $i$ sits at angle

$$
\varphi_i = \varphi_0 + \frac{2\pi i}{n}, \qquad i = 0, 1, \dots, n - 1,
$$

offset from the center by $(R\cos\varphi_i,\; R\sin\varphi_i)$ in the plane across the axis: $(x, y)$ for `axis=z`, $(y, z)$ for `axis=x`, and $(z, x)$ for `axis=y`.

- $\varphi_0$: `start_angle`
- $R$: `radius`
- the center: `center`

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `center` | point | `[0, 0, 0]` | The circle's center. |
| `radius` | length (µm) | *required* | Its radius. |
| `axis` | `x`, `y`, `z` | `z` | The axis it goes around. |
| `start_angle` | angle (rad) | `0` | Where the first neuron is. |

## Record: set

*Written as `sets=[…]` in [network](#record-network).*

**Purpose:** a named group of neurons that can mix populations, single neurons, ranges of names and earlier sets.

**What it does:** its name can then be used wherever neurons are expected (a connection's `from` and `to`, another set's `members`). A neuron listed twice is included once. With `node=`, the set's neurons run on that machine, unless they're pinned themselves or by their population; a neuron in several pinned sets goes with the first.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `name` | name | *required* | Its name; connections and other sets refer to it. |
| `members` | neurons | *required* | Populations, sets, neuron names and id ranges. |
| `node` | name of a node | – | The machine its neurons run on (unless they're pinned themselves). |
