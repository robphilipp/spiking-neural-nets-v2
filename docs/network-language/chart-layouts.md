# Chart layouts

*Part of [the network language](README.md).*

A **chart layout**, or **view**, sets up the Run page's charts for a network and an input file: which charts are
shown and in what order, which neurons each one shows, how spikes are grouped into rates, the colors and widths of
the series, legends, the time window and how the charts take in data. It is a TOML file in the project folder whose
name ends in `.view.toml`, for example `views/assemblies.view.toml`. You can write one by hand, or save the Run page's
charts as one.

Without a view, the Run page shows its [default layout](#the-default-layout).

## Choosing a view: `[[views]]` in project.toml

`project.toml` says which view goes with which network and input file, in a list of `[[views]]` tables:

```toml
name = "engram-ei"
network = "network.boo"
inputs = ["encode-and-recall.inputs.toml", "three-assemblies.inputs.toml"]
selected_inputs = "three-assemblies.inputs.toml"

# The three-assemblies run, whatever the network.
[[views]]
inputs = "three-assemblies.inputs.toml"
file = "views/assemblies.view.toml"

# Every network in variants/, with any input file.
[[views]]
network = "variants/*.boo"
file = "views/variant.view.toml"

# Everything else on the main network.
[[views]]
network = "network.boo"
inputs = "*"
file = "views/default.view.toml"
```

| Key | Default | What it is |
| --- | --- | --- |
| `network` | `"*"` | A pattern for the network file, relative to the project folder |
| `inputs` | `"*"` | A pattern for the selected input file, relative to the project folder |
| `file` | *required* | The view file, relative to the project folder; it must be inside it (no `..`, no leading `/`, no `\`) |

In a pattern, `*` matches any run of characters (none, or `/` too); every other character matches only itself, and
the pattern must match the whole name. So `three-*.inputs.toml` matches `three-assemblies.inputs.toml`, and `*`
matches anything.

The tables are tried **in order**, and the **first** whose `network` and `inputs` both match gives the view. With no
input file selected, `inputs` is matched against the empty name, which only `*` matches. If no table matches, or
there are none, the Run page uses its default layout.

In the example: three-assemblies uses `assemblies.view.toml` on every network, a network in `variants/` with another
input file uses `variant.view.toml`, `network.boo` with any other input file uses `default.view.toml`, and any other
network gets the default layout.

Errors in `[[views]]` stop the project from loading:

| Error | Cause |
| --- | --- |
| `project.toml: views must be a list of [[views]] tables` | `views` is not an array of tables |
| `project.toml: views[2].network must be a file name or pattern` | `network` or `inputs` is empty or not text (`views[2]` is the second table) |
| `project.toml: views[2].file must be a file name` | `file` is missing, empty or not text |
| `project.toml: views[2].file must be inside the project folder` | `file` contains `..` or `\`, or starts with `/` |

## A complete example

The engram-ei project (in `test-data/samples/engrams/engram-ei/`, as `views/assemblies.view.toml`) encodes three assemblies
one after another, then cues each one: A is `exc-0` to `exc-79`, B is `exc-80` to `exc-159`, and C is `exc-140` to
`exc-219`, so B and C share 20 cells. This view shows the assemblies' cells and some inhibitory cells in a raster,
each assembly's rate in its own color, the input's on-times shaded behind both, and the 3D view colored like the
rates:

```toml
name = "Three assemblies"     # shown on the Run page
window_s = 5                  # a 5 s time window
legend = true                 # every chart has a legend unless it says otherwise
filter = { prefix = "exc-" }  # the Run page's "Show neurons" filter to start with

[stream]                      # how the charts take in data
keep_s = 100                  # the whole 95 s run

# Series styles: the first rule matching a series' name applies. They match neuron names (raster, 3D view) and
# the rate chart's group names (A, B, C, inh) alike. The shared cells exc-140..159 take B's color (B comes first).
[[style]]
regex = "^(A|exc-([0-9]|[1-7][0-9]))$"
color = "#257de0"
[[style]]
regex = "^(B|exc-(8[0-9]|9[0-9]|1[0-5][0-9]))$"
color = "#f47230"
[[style]]
regex = "^(C|exc-(1[4-9][0-9]|2[01][0-9]))$"
color = "#00a888"
[[style]]
regex = "^inh"                # the "inh" group, and the inh- cells
color = "#9a8fb5"
dark_color = "#b8aed6"        # brighter in the dark theme
[[style]]
prefix = "exc-"               # every other exc cell
color = "#8c8c8c"

# The charts, top to bottom.
[[chart]]
type = "raster"
title = "Assemblies A, B, C and some inhibitory cells"
height = 320
neurons = { regex = "^(exc-([0-9]|[1-9][0-9]|1[0-9][0-9]|2[01][0-9])|inh-([0-9]|[1-3][0-9]))$" }
max_rows = 300
bands = true                  # shade the inputs' on-times: the encoding blocks and the recall cues

[[chart]]
type = "rate"
title = "Rate per assembly (Hz per neuron)"
group_by = "regex"
groups = [
  { name = "A", regex = "^exc-([0-9]|[1-7][0-9])$" },
  { name = "B", regex = "^exc-(8[0-9]|9[0-9]|1[0-5][0-9])$" },
  { name = "C", regex = "^exc-(1[4-9][0-9]|2[01][0-9])$" },
  { name = "inh", prefix = "inh-" },
]
aggregate = "mean"
bin_ms = 100
y = { min = 0, max = 30, auto = true }
bands = true

[[chart]]
type = "membrane"
neurons = { names = ["exc-0", "exc-80", "inh-0"] }
legend = false

[[chart]]
type = "weights"

[[chart]]
type = "network3d"
color_by = "style"
```

The cells `exc-140` to `exc-159` are in both B and C, and their spikes count in both groups' rates (see
[Groups](#groups-group_by)).

## Top-level keys

Every key is optional.

| Key | Default | What it is |
| --- | --- | --- |
| `name` | `"Untitled"` | The layout's name |
| `window_s` | the page's own | The time window of the raster and the time charts, in s; above 0. A value the window selector doesn't offer is added to its choices |
| `legend` | `false` | The charts' legends: `true`, `false`, or [a table](#legends) saying how they're laid out and where. A chart's own `legend` overrides it |
| `filter` | the page's own | The Run page's "Show neurons" filter to start with: `{ prefix = "…" }` or `{ regex = "…" }` (not `names`) |
| `[stream]` | | How the charts take in data (below) |
| `[[group]]` | none | [Groups](#groups-group) of neurons, with a color each, that the charts share (below) |
| `[[style]]` | none | Series styles (below) |
| `[[chart]]` | the default layout's | The charts, in order (below). With none, the view has the [default layout](#the-default-layout)'s charts |

No other key is allowed, here or in any table below: an unknown key is an error.

### Legends

`legend` is `true` or `false`, or a table that also says how the legend is laid out and where it goes:

```toml
legend = { layout = "column", position = "right" }
```

| Key | Default | What it is |
| --- | --- | --- |
| `show` | `true` | Whether the legend shows. A table without `show` means shown; `{ show = false }` hides it |
| `layout` | `"row"` | Its entries side by side (`"row"`), or one under another (`"column"`) |
| `position` | `"below"` | Where it goes: `"below"` or `"above"` the chart, to its `"right"` (the chart narrows to make room), or over a corner of the plot: `"top-left"`, `"top-right"`, `"bottom-left"`, `"bottom-right"` |

At the top level, `legend` is every chart's; a chart's own `legend` overrides it, key by key. So with
`legend = { position = "right" }` at the top, a chart's `legend = { layout = "column" }` is shown, in a column, on the
right. Only the rate and membrane charts have legends. Saving writes `true` or `false` when there's no `layout` or
`position`, and the table otherwise.

## `[stream]`

How the live charts take in and keep data. These are the Run page's chart settings, and a view sets them when it
applies. Each key is optional; one left out keeps the page's setting.

| Key | Allowed | What it is |
| --- | --- | --- |
| `buffer_ms` | $\ge 0$ | How long a chart gathers incoming data before drawing it, in wall-clock ms |
| `update_ms` | $\ge 16$ | How often the engine sends the charts' data, in wall-clock ms |
| `keep_s` | $> 0$ | How much simulated time the charts keep, in s |
| `cadence` | `true`, `false` | Move the time axes on every display frame, so charts scroll smoothly between updates (at any set speed, not as fast as possible) |

## Neuron selectors

Charts, groups and style rules pick neurons (or series) **by name**, with exactly one of:

| Key | Picks |
| --- | --- |
| `prefix = "exc-"` | names starting with the text; `""` picks every name |
| `regex = "^exc-[0-9]$"` | names matching the regular expression, anywhere in the name unless `^` and `$` anchor it; `""` picks every name |
| `names = ["exc-0", "inh-3"]` | exactly these names |

A regular expression is JavaScript's, with the `u` (Unicode) flag. It is an error if it doesn't compile, or if it
could take exponential time on some names: nested repetition such as `(a+)+` is refused, since every regular
expression is tested against every neuron's name, again on every redraw. This holds for every regular expression in
a view: selectors, groups, `filter` and `capture`. Write it
in a TOML basic string with backslashes doubled (`"\\d"`), or in a literal string (`'\d'`).

Where a selector is a value of its own (a chart's `neurons`), it is an inline table: `neurons = { prefix = "exc-" }`.
In a group or a style rule, its key sits beside the other keys.

## Groups: `[[group]]`

Each `[[group]]` table names some neurons and gives them a color, once for the whole layout. Charts list the groups
they show by name:

```toml
[[group]]
name = "A"
regex = "^exc-([0-9]|[1-7][0-9])$"
color = "#257de0"

[[group]]
name = "inh"
prefix = "inh-"
color = "#9a8fb5"
dark_color = "#b8aed6"

[[chart]]
type = "activity"
groups = ["A", "inh"]

[[chart]]
type = "rate"
group_by = "regex"
groups = ["A", { name = "first ten", regex = "^exc-[0-9]$", color = "#f47230" }]
```

| Key | Default | What it is |
| --- | --- | --- |
| `name` | *required* | The group's name; no two `[[group]]` tables may share one |
| `prefix`, `regex` or `names` | *required* | Its neurons (a [selector](#neuron-selectors)) |
| `color` | none | Its color in every chart: its line in a rate or synchrony chart, and its neurons in the raster, membrane charts and the 3D view |
| `dark_color` | `color` | The color in the dark theme |

Changing a `[[group]]` changes it in every chart that lists it. A chart can also have a group of **its own**, a table
in its `groups` with the same keys, like `first ten` above: other charts don't have it, and its `color` is used for
its line in that chart and nowhere else. Without a `color`, its line follows the style rules.

The [style rules](#series-styles-style) go first: a group's color applies to what no rule matches. A neuron in two
groups takes the color of the one defined first. A group of every neuron (`prefix = ""` or `regex = ""`) colors
only its line.

## Series styles: `[[style]]`

Each `[[style]]` table is a rule: a [selector](#neuron-selectors), required, and how to draw what it picks. A rule is
tested against each series' name: a rate chart's group name (`A`, `inh`, `rate`…), or a neuron's name where a chart
shows neurons. Rules are tried in order, and the **first** that matches gives the series its style; a series no rule
matches takes its [group's color](#groups-group), or the page's usual color.

| Key | Default | What it is |
| --- | --- | --- |
| `prefix`, `regex` or `names` | *required* | Which series (one of them) |
| `color` | the page's color | `"#rgb"`, `"#rrggbb"`, `"#rrggbbaa"` (hex digits), or a single word of letters such as `"red"`; a word isn't checked against the CSS color names, and one the browser doesn't know isn't drawn as intended |
| `dark_color` | `color` | The color in the dark theme |
| `width` | 1 | Line width, px; above 0 |

A rule has one selector. A [`[[group]]`](#groups-group) with a `color` is the simplest way to give a group's rate line
and its cells the same color. With a rule, match both names with one regular expression: `regex = "^(A|exc-([0-9]|[1-7][0-9]))$"` matches the group `A` and the cells `exc-0` to
`exc-79`.

Since the first matching rule wins, a cell in two overlapping groups takes one color in the raster and the 3D view,
that of the first rule that matches it, though it counts in both groups' rates.

## Charts: `[[chart]]`

Each `[[chart]]` table is a chart. `type` is required:

| `type` | The chart |
| --- | --- |
| `raster` | A spike raster: a row per neuron, a dot per spike |
| `rate` | Firing rates over time, one line per group |
| `activity` | A heatmap of the whole network's activity: a row per few cells, colored by their rate in each time bin |
| `synchrony` | How much each group's cells fire together over time (Golomb's χ), one line per group |
| `learning` | Learning and unlearning: the weights by class of synapse, as means, turnover, or each block's change |
| `membrane` | Membrane potentials of chosen neurons over time |
| `weights` | The weight histogram and synapse traces |
| `network3d` | The network in 3D |
| `modulators` | The neuromodulator concentrations, and the buttons that release them |
| `overview` | The whole network at a glance, in the time window or over the whole run |
| `body` | A body that bends as the muscles along its back and its belly pull |

Charts appear in the order written, with two exceptions:

- `modulators` are controls as much as a chart, so they're shown with the run controls, above the charts, wherever
  the layout lists them.
- The time charts' toolbar (rows, window, chart settings, and the layout note with its **?** button) sits just
  before the first `raster`, `rate`, `activity`, `synchrony`, `learning` or `membrane` chart.

Every chart takes these keys too, all optional:

| Key | Default | What it is |
| --- | --- | --- |
| `title` | the chart's usual title | The chart's title |
| `height` | the chart's usual height | Height in px; at least 40 |
| `legend` | the view's `legend` | This chart's legend: `true`, `false`, or [a table](#legends). What the table leaves out is the view's |
| `bands` | `false` | Shade the input sources' on-times (or the trials) behind the time axis; on a heatmap (`activity`, or a `learning` chart's matrix), a strip above the cells |

`weights` and `modulators` take only these. `bands` applies to the time charts: `raster`, `rate`, `activity`,
`synchrony`, `learning` and `membrane`. An `activity` chart has no legend (it has a color bar instead), so it ignores `legend`.

**Input bands.** Each enabled source of the selected input file gives a band for every stretch of time it is on,
labeled with its name; with trials, each trial is a band instead. A `signal` source
is on where its formula is non-zero, so a formula that switches on and off gives a band for each stretch, such as
engram-ei's 1 s encoding blocks and 20 ms recall cues. A formula that doesn't compile shades the source's whole span.
The bands are worked out once for each input file, set of trials and run length. A source with no end is cut off at
the run's `duration_s`, or after an hour if the run has none. Only the part of a band inside the time window is
drawn, so a band that starts exactly where the window ends isn't drawn at all.

### `raster`

| Key | Default | What it is |
| --- | --- | --- |
| `neurons` | the "Show neurons" filter | Which neurons get a row: a [selector](#neuron-selectors). Without it, the rows follow the Run page's filter |
| `order` | `"index"` | The rows' order: `"index"` (network order), `"name"` (by name, numbers in names compared as numbers, so `n-9` before `n-10`), or `"population"` (by population name, then network order) |
| `max_rows` | 300 | The most rows shown, a whole number from 1 to 10000; the first ones in `order` are kept |

With `names`, the rows are in the list's order before `order` applies; names not in the network are left out.

### `rate`

A rate chart sorts neurons into groups and draws one line per group: the group's rate in bins of simulated time.

| Key | Default | What it is |
| --- | --- | --- |
| `group_by` | `"all"` | How neurons are grouped: `"all"`, `"none"`, `"regex"`, `"capture"` or `"population"` (below) |
| `groups` | | With `group_by = "regex"`, required, and allowed only then: the groups, `["A", …]` ([shared](#groups-group)) or `[{ name = "A", regex = "…" }, …]` |
| `capture` | | With `group_by = "capture"`, required (not empty), and allowed only then: a regular expression |
| `neurons` | every neuron | A [selector](#neuron-selectors): only these neurons count, in any grouping. With `group_by = "none"`, required: one line each |
| `aggregate` | `"mean"` | What each point is: `"mean"`, `"sum"` or `"count"` (below) |
| `bin_ms` | 0 | The bin length, in simulated ms; 0 picks about 16 ms, or a frame of data from the engine when that covers more (a run faster than ×1) |
| `y` | `{ min = -1, max = 10, auto = true }` | The y axis: its range from `min` to `max` (`max` above `min`), and with `auto`, scaled to the data |

Each key of `y` is optional: `min` defaults to $-1$ and `auto` to `true`. Left out, `max` is the larger of 10 and
`min` + 10, so `y = { min = 20 }` gives 20 to 30.

#### Groups: `group_by`

| `group_by` | The lines |
| --- | --- |
| `"all"` | One, for every neuron counted. It is named `rate`, or `selected` when `neurons` is given |
| `"none"` | One per neuron that `neurons` picks, named after it, in network order (in the list's order for `names`) |
| `"population"` | One per population, named after it (a single neuron outside any population is its own group) |
| `"regex"` | One per entry of `groups`, in the order listed, named by its `name`. Each entry is the name of a [`[[group]]`](#groups-group), or a table with a `name` and one of `prefix`, `regex` or `names`. A group that matches no neuron still gets a line |
| `"capture"` | One per distinct value of `capture`'s first parenthesized group (or its whole match if there is none) in the neurons' names, in network order of first appearance. A name that doesn't match is in no group |

A rate chart of the whole network (`group_by = "all"`, no `neurons`, `aggregate = "mean"`, `bin_ms = 0`, as in
the [default layout](#the-default-layout)) uses only how many spikes each frame of data has, so it works at every
level of detail. Every other rate chart counts each spike against its neuron's groups, so it needs frames that say
which neuron fired: for a network large enough that the engine sends only spike counts per spatial cell (its
coarsest level of detail), those charts get no points.

With `"regex"`, groups may **overlap**: a neuron is in every group it matches, and each of its spikes counts in each
of those groups' rates. Assemblies that share cells are drawn that way. In every other mode the groups are disjoint.

For example, `group_by = "capture"` with `capture = "^(exc|inh)-"` makes a line `exc` and a line `inh`.

#### Aggregates: `aggregate`

Spikes are gathered into bins. A bin starts where the last one ended and closes at the end of the first frame of data
that makes it at least `bin_ms` long (about 16 ms, with `bin_ms = 0`); its point is drawn at the bin's end. When
simulated time goes back (a new run), the bin being gathered is dropped and a new one starts.

For a bin of length $T$ (ms) and a group $g$, let

- $N_g$: the number of neurons in $g$ (for overlapping groups, each group's own members)
- $c_g$: the number of spikes in the bin from neurons in $g$ (a spike from a neuron in several groups counts in each)
- $a_g$: the number of different neurons in $g$ that spiked in the bin

The point is

$$
r_g = \begin{cases}
\dfrac{1000\, c_g}{N_g\, T} & \texttt{"mean"}\text{: the mean rate per neuron, Hz (0 for an empty group)} \\[2ex]
\dfrac{1000\, c_g}{T} & \texttt{"sum"}\text{: the group's total, spikes/s} \\[2ex]
a_g & \texttt{"count"}\text{: the cells active in the bin}
\end{cases}
$$

The factor 1000 turns per-ms into per-s. `"count"` isn't divided by $T$, so it grows with `bin_ms`.

### `activity`

An activity chart shows what a raster can't at the scale of a whole network: thousands of cells, over seconds. It
pools the cells into rows of a few each (`rows_of`) and colors each row's mean rate (Hz per neuron, as a rate chart's
`"mean"`) in each time bin, dark for silent and bright for busy. An assembly firing together shows as a bright band
across its rows; a network-wide burst as a bright column across them all; a slow drift in the background rate as the
color of the rest changing.

| Key | Default | What it is |
| --- | --- | --- |
| `neurons` | every neuron | Which cells: a [selector](#neuron-selectors) |
| `groups` | none | Groups shown first, in the order listed, `["A", …]` ([shared](#groups-group)) or `[{ name = "A", regex = "…" }, …]` as a rate chart's (e.g. the assemblies). A cell goes in the first group it matches, so overlapping groups share no rows |
| `rows_of` | 10 | Cells per row, a whole number from 1 to 10000 |
| `order` | `"index"` | The order of the cells in no group, as a raster's `order` |
| `bin_ms` | 50 | Each cell's time bin, in simulated ms (at least 1) |
| `scale_auto` | `true` | The top of the colors follows the data: the 99th percentile of the rates in view, rising at once and easing down. The chart's *Scale to the data* checkbox sets it |
| `scale_max` | none | The rate (Hz) at the top of the colors with `scale_auto = false` (without a `scale_max`, the top follows the data) |
| `colormap` | `"magma"` | The colors, low to high: `"magma"`, `"viridis"`, `"inferno"`, `"plasma"`, `"cividis"` or `"greys"` (white to black) |

The rows: each group's cells (in network order), `rows_of` to a row, named by the group and their places in it
(`A 1–10`, `A 11–20`, …); then the other cells in `order`, a row never mixing two populations, named the same way by
population (`exc 1–10`, …, `inh 1–10`). With `rows_of = 1` a row is a cell, named after it. Row names show up to 60
rows; hovering a cell names its row and shows its bin, its rate, and the row's mean and highest rates.

The bins are exactly `bin_ms` long and start at its multiples (0, 50, 100, … ms); each spike counts in the bin it falls
in. Diagonal gray lines mark a bin without data, where the stream lost frames: a silent bin has the color of 0 Hz.

```toml
[[chart]]
type = "activity"
title = "Activity: the assemblies, then the rest"
groups = [
  { name = "A", regex = "^exc-([0-9]|[1-7][0-9])$" },
  { name = "B", regex = "^exc-(8[0-9]|9[0-9]|1[0-5][0-9])$" },
]
bin_ms = 50
scale_auto = false
scale_max = 40
```

Like a rate chart other than the whole network's, it counts each spike against its cell, so it needs frames that say
which neuron fired (see [`rate`](#rate)).

### `synchrony`

A rate says how much a group fires; synchrony says whether its cells fire *together*. A synchrony chart draws, for
each group, Golomb's $\chi$ over a sliding window: for $N$ cells whose spike counts in bins of `bin_ms` over the window
are $c_{ib}$, with the group's signal $m_b = \frac{1}{N}\sum_i c_{ib}$,

$$
\chi^2 = \frac{\operatorname{Var}_b(m_b)}{\frac{1}{N}\sum_i \operatorname{Var}_b(c_{ib})}
$$

$\chi$ is 1 when the cells fire in lockstep and about $1/\sqrt{N}$ when they fire independently, so compare groups of
similar size (or of the same `sample`). Silent cells count, with no variance. A rising $\chi$ in an assembly during
learning is its cells binding together; a network-wide jump is a burst or an oscillation taking hold.

| Key | Default | What it is |
| --- | --- | --- |
| `group_by`, `groups`, `capture`, `neurons` | `group_by = "population"` | The lines, as a [rate chart's](#groups-group_by) |
| `window_ms` | 1000 | The window $\chi$ is measured over, in simulated ms; at least two bins |
| `step_ms` | 250 | The time between points, in simulated ms |
| `bin_ms` | 5 | The bin spikes are counted in, in ms: the time scale of "together" |
| `sample` | 300 | At most this many cells of each group (an even spread over it, in network order), to bound the cost |

The first point comes once a whole window has gathered, at the window's end; then one every `step_ms`. The y axis
runs from 0 to 1. Like a grouped rate chart, it needs frames that say which neuron fired, and for its bins, when
(frames that give only counts put a frame's spikes at its end).

```toml
[[chart]]
type = "synchrony"
title = "Synchrony: the assemblies and the inhibitory cells"
group_by = "regex"
groups = [
  { name = "A", regex = "^exc-([0-9]|[1-7][0-9])$" },
  { name = "inh", prefix = "inh-" },
]
window_ms = 500
step_ms = 100
```

### `learning`

The `weights` chart shows the distribution of all the weights; a learning chart asks *which* weights are changing:
is an assembly binding (its within-assembly weights rising), is it being overwritten (falling), is the background
drifting? It sorts the synapses into classes and follows each class as the engine sends the weights that have changed.

| Key | Default | What it is |
| --- | --- | --- |
| `show` | `"mean"` | `"mean"`, `"turnover"` or `"matrix"` (below) |
| `groups` | none | Groups (e.g. the assemblies), `["A", …]` ([shared](#groups-group)) or `[{ name = "A", regex = "…" }, …]`. A cell goes in the first group it matches |
| `bin_ms` | 500 | The bin, in simulated ms: a point (or a column of the matrix) per bin |
| `relative` | `false` | With `show = "mean"`, allowed only then: each class's mean over its starting mean |
| `scale_max` | 2 | With `show = "matrix"`, allowed only then: the colors span ± this log₂ change (2: from a quarter to four times) |

**The classes.** With groups, an excitatory synapse is `within` (both its cells in one group), `between` (in two
groups), `into groups` (from a cell in none to a cell in a group), `out of groups` (the other way) or `rest` (neither
cell in a group), and an inhibitory synapse is `inhibitory`; classes with no synapses are left out. Without groups,
the classes are the populations' pairs: `exc→exc`, `inh→exc`, and so on.

| `show` | The chart |
| --- | --- |
| `"mean"` | A line per class: its mean weight (mV), or with `relative`, its mean over its mean at the start |
| `"turnover"` | Two lines per class: `within +`, its potentiation, and `within −`, its depression (as a negative), each summed over the bin, per synapse per second |
| `"matrix"` | A heatmap with a row per block, `A→B` for the synapses from A's cells to B's (a cell in no group is in its population: `exc→A`, `inh→A`), colored by $\log_2$ of the block's mean weight over its mean at the start: white unchanged, red learned (stronger), blue unlearned (weaker) |

Learning and unlearning read off directly: in `"mean"`, a class's line rising or falling; in `"turnover"`, whether
potentiation outweighs depression or the two balance (much turnover with no net change is a class churning in
place); in `"matrix"`, which blocks redden and which fade, for instance A→A and B→B strengthening as the assemblies
form while exc→A fades as they detach from the rest.

```toml
[[chart]]
type = "learning"
show = "matrix"
title = "Which blocks learn, which unlearn"
groups = [
  { name = "A", regex = "^exc-([0-9]|[1-7][0-9])$" },
  { name = "B", regex = "^exc-(8[0-9]|9[0-9]|1[0-5][0-9])$" },
]
bin_ms = 1000
```

A change is the move between two weights the engine sent for a synapse, one frame of the stream apart, so moves
back and forth within a frame cancel: turnover is a lower bound at the time scale of the stream's frames. (There is one
per chart update, by the charts' update rate, or fewer if very many weights change all the time.) The chart
needs the network to list its synapses (networks of up to 500,000 synapses do), so that each synapse's cells are
known; for a bigger network it says so instead. It has its own stream of the weights, so it works with or without a
`weights` chart in the layout.

### `membrane`

| Key | Default | What it is |
| --- | --- | --- |
| `neurons` | *required* | Whose membrane potentials to draw: a [selector](#neuron-selectors) |

A membrane chart draws a line per neuron, named after it, in the selector's order: network order for `prefix` and
`regex`, and the list's order for `names`. Its line colors come from the [style rules](#series-styles-style).

### `network3d`

| Key | Default | What it is |
| --- | --- | --- |
| `color_by` | `"none"` | How the neurons are colored, and the 3D view's **Color** choice to start with: `"none"` (**Type**: excitatory and inhibitory neurons in their own colors), `"style"` (**Layout**: the [style rules](#series-styles-style) matched against neurons' names, the first that matches; neurons no rule matches are gray), `"population"` (**Population**: a color per population), or `"set"` (**Sets**: a color per [set](reference-network.md#record-set) in the network file; a neuron in several has the color of its smallest set, which says most about it, and neurons in none are gray). With all but `"none"`, inhibitory neurons are drawn as rings, excitatory ones filled |
| `shown` | `true` | Whether the 3D view starts shown |
| `connections` | `true` | Whether the 3D view draws the connections (all of them faintly, in a network of up to 50,000, and the selected neurons'), and its **Connections** switch to start with. Without them, a neuron's connections still show while the pointer is on it |
| `shape` | `true` | Whether the 3D view draws the network's [shape](reference-network.md#record-shape) around it, if the network file gives one, and its **Shape** switch to start with |
| `neuron_size` | `1` | How large the neurons are drawn, times their usual size (which goes by how far apart they are): 0.25 to 16. The 3D view's **Size** slider starts from it |
| `back`, `belly` | the network's | The muscles along the back and the belly of the body it bends with, as in a [`body`](#body) chart: a [selector](#neuron-selectors) each. Both or neither |
| `bend` | `1` | How strongly the body bends, times the usual; above 0 |
| `bending` | `true` | Whether the 3D view bends, if there is a body, and its **Bend** switch to start with |
| `muscles` | `true` | Whether the 3D view draws the body's muscles, if there is a body, and its **Muscles** switch to start with |

If the network file gives a [`body`](reference-network.md#record-body), or the layout says which neurons are its muscles,
the 3D view bends as they pull, the same way as the [`body`](#body) chart, and takes the network's shape, neurons and
connections along. The bend comes on top of the curve that the network has at rest, in the plane of its back and belly.
The middle of the body stays in place. This is for looks only: the neurons' positions in the network, the connections'
lengths and their delays stay as they are. A network of more than 5,000 neurons doesn't bend.

The body's muscles are drawn as strips just inside its wall: blue along the back and red along the belly, as in the body
chart. The harder one pulls, the stronger its color, and the shorter and thicker it gets (that much is a choice, so that you
see it). Each lies where its neuron is along and around the body, and reaches halfway to its neighbors in the same row, as
the network file doesn't give a muscle's length. The **Muscles** switch hides them.

If the network file has neurons that feel [touch](reference-neuron-settings.md#record-touch), there is a **Touch** switch,
off to start with. With it on, press the mouse on the body to touch it there:

- A ring marks the place, and the neurons that feel it are marked and named. Pointing at the body shows them before you press.
  Where nothing feels it, the ring is gray.
- They get input for as long as you hold the button. Move along the body to touch it elsewhere. A quick click counts as a
  touch of 300 ms in the simulation.
- Drag beside the body to turn the view.
- It needs a run at a set speed, not one as fast as possible, and not a replay. The input and what comes of it are in the
  recording, but a replay doesn't mark the touch.

The view starts zoomed so that the whole network fits, with room for the body to bend if it has one. Once you turn, move or
zoom it, it stays as you left it.

### `overview`

| Key | Default | What it is |
| --- | --- | --- |
| `cadence` | as the other charts | `true`: scroll the time window smoothly between updates, a moment behind the run; `false`: move it with each update. Left out, it follows the page's **Cadence** setting. Like that setting, it has no effect as fast as possible; nor on **Whole run**, on a part that is looked at closer, or in a replay |

The whole network at a glance: a row per few neighboring neurons, colored by their mean rate (Hz per neuron) in each
stretch of time.

- **Last … s** shows the page's **Time window**, in step with the other time charts. It also follows their **Update rate**,
  **Freeze charts** and **Reset zoom**.
- **Whole run** shows everything from the run's start, however long it is.
- **The rows** go population by population, and within a population from one end to the other along its longest side.
  So activity that travels through the network shows as a slope. A row stands for 1 neuron in a network of up to 256, for
  about 20 in one of 5,000, and for more if the chart isn't high enough for all of them.
- **The columns** are as narrow as fits, from 10 ms. Over the whole run they get wider as it gets longer.
- **The colors** end at the rate that 99% of the cells above 0 stay below, so a short burst doesn't leave the rest dark.
- **Drag across a part** to look at it more closely, down to 10 ms, however long ago it was. The chart holds still
  meanwhile. **Last … s**, **Whole run** or a double click goes back.
- **Single spikes** take the place of the cells once a part has no more than 50,000 of them: a dot for each, at its exact
  time. Point at one to see which neuron it is. Drag again for less than 10 ms, down to 1 ms.
- **Save this part** keeps the part shown as a recording of its spikes, though the run wasn't recorded. It's then on the
  Recordings page, to replay or export.
- **In a replay** it always shows the whole recording, with a line where the replay is. A click goes there (stop it
  first).

The engine always counts every spike for it, whatever the other charts show and however fast the run is; that costs
next to nothing. The counts stay until the network is built again or reset. To keep a run for longer, record it. After
hours of a run the oldest detail goes: then it is 100 ms at best that long ago.

The single spikes are the last 30 million or so (on a cluster, of each machine). In a network of 5,000 neurons that fire
10 times a second that is 10 minutes. The chart says so if you look at a time that is too long ago.

### `body`

| Key | Default | What it is |
| --- | --- | --- |
| `back` | the network's | The muscles along the body's back: a [selector](#neuron-selectors) |
| `belly` | the network's | The muscles along its belly: a selector. Both or neither |
| `bend` | `1` | How strongly the body bends, times the usual; above 0 |

The network file can say which neurons are the muscles, and how the body moves: it gives a
[`body`](reference-network.md#record-body), and each muscle a [`muscle`](reference-neuron-settings.md#record-muscle)
setting. Then `type = "body"` is all that the layout needs. For other muscles, or a network file without a body, choose
them here:

```toml
[[chart]]
type = "body"
back = { regex = "^MD" }
belly = { regex = "^MV" }
```

What the network makes a body do: a body from the side that bends, at each place, toward the side whose muscles fire
more. The back is drawn at the top, in blue, and the belly in red, each as strongly as its muscles pull.

- **The muscles** are ordinary neurons in the network, each spike a twitch. A pull fades within about 150 ms (the network
  file's `pull_time`).
- **Where they are along the body** follows from their positions: along the network's
  [shape](reference-network.md#record-shape), if it has one, else along the longest side of the space they take up. The
  end where the positions, or the shape's points, begin is on the left.
- **How far it bends** goes by the difference between the sides, in Hz. A side that fires 25 Hz more than the other bends
  the body to about three quarters of the most it can; `bend = 2` takes half that.
- **It's a picture of the muscles, not a simulation of a body.** There is no ground to push against, so it shows the shape
  and not where the body would go. The neurons
  only feel the bend if the network says so ([stretch](reference-neuron-settings.md#record-stretch)).

It needs to know which neurons fired, so it stays straight, and says so, when a very large network sends only counts per
region.

### Saving bursts

You don't have to watch for a seizure, or record everything, to have it in detail. With **Save bursts** on (in the run
panel) a run saves a recording of the spikes around each burst by itself:

| Setting | In `project.toml`, under `[run.moments]` | Usual |
| --- | --- | --- |
| Save bursts | `on` | `false` |
| Above (Hz): a burst begins when the mean rate per neuron, over 100 ms, gets this high | `above_hz` | 50 |
| Rate of: the whole network, any population (whichever fires fastest), or one | `population` (none, `"*"`, or a name) | whole network |
| Before (s), After (s): how much is saved from before the burst, and from its beginning on | `before_s`, `after_s` | 2, 2 |

After a burst the rate has to stay below for a second before the next one counts, and a run saves 20 at most. You can
change the settings during a run. The recordings are on the Recordings page, named after the network and the time of the
burst. They have the spikes, and up to 5 million connections with the weights they had when it was saved, but no
membrane potentials and no weights over time.

## The default layout

The Run page's layout without a view, and the charts of a view with no `[[chart]]`, is the same as this view:

```toml
name = "Default"
legend = false

[[chart]]
type = "network3d"

[[chart]]
type = "overview"

[[chart]]
type = "raster"               # its rows from the "Show neurons" filter, at most 300

[[chart]]
type = "rate"
title = "Population rate (Hz per neuron)"
group_by = "all"              # one line, "rate": the whole network's mean rate per neuron
aggregate = "mean"
bin_ms = 0
y = { min = -1, max = 10, auto = true }

[[chart]]
type = "weights"

[[chart]]
type = "modulators"
```

It sets no time window, filter or stream settings, so the page keeps its own. On the page, the modulators come first,
with the run controls (see [Charts](#charts-chart)).

## Errors

A view file with an error isn't used: the Run page shows its default layout, and the layout note shows the error.
The same happens when the view file that `[[views]]` names is missing. **Fix in the editor**, beside the error, opens
the file's text in the [layout editor](#editing-the-layout), with the error marked at its key.

Every message starts with the file's name. Only a TOML syntax error gives a line: the TOML reader's message, with the
line and column. Every other error names the setting by its key path instead: `chart[2]` is the second
`[[chart]]` table, `style[1]` the first `[[style]]`, `group[1]` the first `[[group]]`, and `chart[2].groups[3]` the third entry of that chart's
`groups`. The messages, with `…` standing for the setting:

| Message | Cause |
| --- | --- |
| `… isn't a setting here (expected one of …)` | an unknown key, or a key the chart's type doesn't take |
| `… must be a table` | e.g. `stream = 5`, or a chart's `neurons = "exc-"` |
| `… must be a list (of [[…]] tables, or an inline [{ … }, …])` | `style` or `chart` (or a chart's `groups`) isn't a list |
| `… must be text` | e.g. `name = 3`, or a group without a `name` |
| `… must be true or false` | `legend`, `bands`, `cadence`, `shown`, `scale_auto` or `y.auto` |
| `… isn't valid (…)` | a number out of range, or not a number, e.g. `window_s isn't valid (-1)` |
| `… must be one of … (got …)` | a choice not allowed, e.g. `chart[1].type must be one of raster, rate, activity, synchrony, learning, membrane, weights, network3d, modulators (got pie)` |
| `chart[1].type is missing (one of …)` | a chart without `type` |
| `… must be a color like "#1f77b4" or "red" (got …)` | a color that is neither `#` and 3, 6 or 8 hex digits nor a word |
| `… needs prefix, regex or names` | a style rule, group or `neurons` without a selector |
| `… needs prefix or regex` | `filter` without either |
| `… has prefix and regex: give one` | more than one selector key (also in `filter`) |
| `….names must be a list of neuron names` | `names` isn't a list of text |
| `….regex: not a regular expression: …` | a regular expression that doesn't compile (`….capture: …` for `capture`) |
| `….regex: this regular expression could take exponential time on some names (nested repetition, like (a+)+); simplify it` | an unsafe regular expression (`….capture: …` for `capture`) |
| `group[2].name: there is already a group named "A"` | two `[[group]]` tables with one name |
| `chart[1].groups[2]: no [[group]] is named "B" (there are A, inh)` | a chart lists a group the layout doesn't define |
| `chart[1]: group_by = "regex" needs groups` | `group_by = "regex"` without `groups` |
| `chart[1]: group_by = "none" needs neurons (one line each)` | `group_by = "none"` without `neurons` |
| `chart[1]: group_by = "capture" needs capture, a regular expression (e.g. "^(exc\|inh)-")` | `group_by = "capture"` without `capture`, or with `capture = ""` |
| `chart[1].groups is only for group_by = "regex" (group_by is "…")` | `groups` with another `group_by` |
| `chart[1].capture is only for group_by = "capture" (group_by is "…")` | `capture` with another `group_by` |
| `chart[1].y: max must be above min` | `y.max` at or below `y.min` |
| `chart[1]: a membrane chart needs neurons` | a membrane chart without `neurons` |

## On the Run page

When a view applies (on opening the project, selecting another input file, or building the network), the Run page
lays out its charts from it, sets its time window and "Show neurons" filter, shows or hides the 3D view and sets its
**Color** choice (from `color_by`) its **Connections** switch (from `connections`) and its **Size** (from `neuron_size`), and sets the chart settings from `[stream]`. Every setting the view leaves out (`window_s`, `filter`, each `[stream]` key) keeps
the page's current value. If the view file is missing or doesn't parse, the page uses the default layout and the
layout note shows the error.

Legends point at what they name: hovering an entry in a rate or membrane chart's legend highlights its line, and
hovering a line highlights its entry. Under the 3D view, a key explains its colors (one entry per color rule and per group, per
population or per set, then "no color rule" or "in no set" for the gray neurons, and the excitatory and inhibitory marks); hovering an entry
picks out its neurons (all of a set's, also those with a smaller set's color) and fades the rest. The full-window 3D view has the same Color choice, in its figures' strip,
and the same key; it and the panel share one setting.

### Modified, and Revert

The layout note, at the foot of the run panel (open the panel with its arrow, if it's collapsed), reads **Layout:
assemblies.view.toml**, and **Layout: assemblies.view.toml ·
modified** once the page's settings differ from what the layout set (as it was applied, or as last saved). Only
these settings count: the time window, the "Show neurons" filter, whether the 3D view is shown, its Color
choice, Connections switch and Size, and each `[stream]` setting. With the run panel collapsed, "layout modified" shows beside the run controls. Changing a setting back clears "modified". Changes in the [layout editor](#editing-the-layout) count too,
until they're saved or discarded.

While the page is modified, **Revert** puts those settings back as the layout set them. Your changes otherwise stay as
you leave the page and come back; the view file is unchanged until you save.

### Save layout

**Save layout** writes the layout to its file, with the page's settings: `window_s` and every `[stream]` key always,
`filter` when the layout or the page has one, and the 3D view's `shown`, `color_by` (its Color choice), `connections` and `neuron_size`. The charts, styles and other keys are the
file's, in its order (`modulators` included where the layout lists them, though the page shows them with the run
controls).

> **Saving rewrites the file.** It writes the same layout, not the same text: comments and formatting in a
> hand-edited file are lost, settings at their defaults are left out, and a rate chart always writes `group_by`,
> `aggregate` and `y`. Keep a copy, or use version control, if your comments matter. Saving after an edit in the
> layout editor's [Text tab](#the-text-tab) is the exception: it writes the text as you typed it.

If the file is broken (it doesn't parse), Save layout overwrites it with the default layout plus the page's settings.
To keep your work, use **Fix in the editor** instead.

With no view for this network and input file, Save layout asks for a name (**Save** or Enter to go on; **Cancel** or
Escape to stop), and what the layout applies to:

- **for** the selected input file (the default);
- **for input files like it**: a pattern, where `*` stands for any text. It starts from the name the input file
  shares with others, for example `learn-and-recall-*` for `learn-and-recall-noisy.inputs.toml` beside
  `learn-and-recall-some-noise.inputs.toml`. A pattern must match the selected input file, so the new layout shows;
- **for any input file** (`*`), including ones added later.

In a project with several networks, it also asks which of them: **on** the network in use, **on networks like it** (a
pattern), or **on any network** (`*`, the default).

Below, the form says which input files and networks the choice applies to, and which keep the layout an earlier `[[views]]` table
gives them (the first match wins, and the new table comes last). Save creates `views/<name>.view.toml`, with the name
made safe for a file name, and adds a `[[views]]` table to the end of `project.toml`:

```text
[[views]]
network = "<the network, its pattern, or *>"
inputs = "<the input file, its pattern, or *>"
file = "views/<name>.view.toml"
```

`project.toml` is written as it was last saved plus that table, so other unsaved changes to the project stay unsaved.

Save layout is turned off without a project folder (in the web app, or for a project not yet saved); its tooltip says
why.

### Editing the layout

**Edit layout**, beside Save layout, opens the layout editor: a panel on the right of the Run page. The pencil in a
chart's header opens it at that chart. Drag its left edge to widen it; it starts at half the window at most, so the
charts stay in view. Everything you change applies to the page at once, as a draft: the page shows the draft, the
layout note says **modified**, **Save layout** (in the panel or on the page) writes it, and **Discard changes** (or
**Revert**) drops it. Closing the panel keeps the draft.

On the left, the panel lists **General** (the name, window, legend, "Show neurons" filter and `[stream]`),
**Groups** (the [groups](#groups-group) the charts share), **Colors** (the [series styles](#series-styles-style), first match wins), and the charts, top to bottom. Each chart
can be moved up or down or removed, and **Add a chart** adds one of each type. The **?** beside a section's title
opens this page at that section.

The forms help you pick neurons:

- Each [selector](#neuron-selectors) shows what it picks in the built network, for example
  `8 neurons: exc-0, exc-1, exc-2, exc-3, …`, or says it picks none. **Pick** fills it in from the network's
  populations, or from its numbered name families (`engram-L-0` to `engram-L-7` gives `^engram-L-[0-7]$`).
- A chart's groups show their sizes, and say which overlap (`A and exc share 8 neurons, which count in both
  lines.`) and whether they're **shared** or for **this chart only**. Editing a shared group, here or in Groups,
  changes it in every chart; removing it here only leaves it out of this chart. **The layout's other groups** adds
  the ones this chart doesn't show yet. **Add a group**, **One per population** and **one per family** make shared
  groups, skipping names already taken, in colors the layout doesn't use yet. **For this chart only** adds a group
  other charts don't have, and **Share with the other charts** makes the chart's own groups the layout's. In Groups,
  **Color by palette** recolors them all.
- A warning sign marks a chart, Groups or Colors when something won't show as you'd expect: a selector or group that picks
  no neuron, a raster that picks more neurons than its `max_rows`, a membrane chart with more than 20 traces, a rate
  chart on a very large network (which may get only per-region counts), or a color rule that matches no neuron and
  no rate line, or that hides a group's color. Hovering the notes at the panel's foot lists them all.

**Start from** replaces the draft with a starting point: the [default layout](#the-default-layout), **By
population** (a rate line and color per population, when there are two or more), or **By** a name family's parent,
such as **By engram** for `engram-L-…`, `engram-T-…` and so on (a rate line and color per family).

With no view for this network and input file yet, Save in the panel asks for the new layout's name, and what it
applies to, in the panel's foot, then creates it as [Save layout](#save-layout) does.

#### The Text tab

The **Text** tab shows the draft as the view file's TOML, in an editor with:

- **suggestions** of what fits where the cursor is: the keys of the table it's in (a chart's keys for its type), a
  key's choices (`type`, `group_by`, `aggregate`, `order`, `color_by`, `true`/`false`), the tables after `[`, and,
  inside a selector's quotes, the network's populations and neuron names. They appear as you type a quote, `[`, `{`,
  `=` or a space; Ctrl+Space asks for them anywhere.
- **help** for each key when you hover over it.
- **errors** marked at the key they name, and shown below the text. Until the text is valid, the page keeps the last
  valid draft.

Saving after an edit in the Text tab writes the text as you typed it, comments and all. An edit in a form after that
writes the layout afresh, as Save layout does. Escape in the text closes its suggestions or help, not the panel.

