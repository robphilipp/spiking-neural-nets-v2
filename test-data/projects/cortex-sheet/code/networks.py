"""Writes the project's networks, and the inputs kick, pattern, groups and turns, and the view turns: python3 networks.py"""
import os
import tempfile

import numpy as np

import sheet as S
import studies

COMMON = """//
// 4000 excitatory and 1000 inhibitory cells at random places in a sheet of 2 x 2 x 0.1 mm. Each cell listens to about 180
// excitatory and 45 inhibitory cells within 0.5 mm, more of them nearby. Half of all transmissions fail. A cell needs input
// from outside to fire: use `outside`, `kick`, `pattern`, `groups` or `turns`."""
NETWORKS = {
    "irregular": (dict(ee=.6, ei=2, ie=5, ii=2.5), """// # Sheet, irregular firing
//
// **Weak excitation between the excitatory cells (0.6 mV).** They fire about 3 times a second at irregular times, and
// hardly together."""),
    "waves": (dict(ee=.9, ei=2, ie=5, ii=2.5), """// # Sheet near the border
//
// **Excitation between the excitatory cells is 0.9 mV**, just below where the sheet starts to fire together. Bursts of
// firing arise in places and involve part of the sheet."""),
    "differing": (dict(ee=.9, ei=2, ie=5, ii=2.5, spread=3), """// # Sheet near the border, cells that differ
//
// **The excitatory cells' thresholds differ** (SD 3 mV, in eight groups, exc0 the lowest). A few cells then fire a lot and most
// little, as in cortex. Waves arise as in the sheet of equal cells."""),
    "timing": (dict(studies.LEARNING, stdp=studies.STDP), """// # Sheet that learns by spike timing
//
// **Excitation learns by spike timing** (the triplet rule), sped up about three times. Inhibition learns and excitation is scaled,
// toward 4 Hz on average, with a target of its own for each of the eight groups. Waves get weaker while it learns. Use `pattern`
// to teach it a direction."""),
    "turns": (dict(studies.LEARNING, **studies.lesson("slow-l")), """// # Sheet whose groups take turns
//
// **Two groups learn, and then take turns without being activated.** Use `turns`: the lessons end after 36 s, and from then on the groups
// hold for about 0.7 s each and hand over to each other. Excitation has a large slow part (NMDA receptors, 40 times the charge of the
// fast part, gated by voltage), excitatory cells adapt, and excitation learns by spike timing. Inhibition learns and excitation is
// scaled as in `network-timing`, but ten times slower."""),
    "bursts": (dict(ee=1.2, ei=2, ie=5, ii=2.5), """// # Sheet, bursts
//
// **Strong excitation between the excitatory cells (1.2 mV).** The whole sheet fires together, over and over."""),
    "learning": (dict(ee=1.2, ei=2, ie=1.5, ii=2.5, istdp=(4, .1), scaling=(4, 20)), """// # Sheet that learns its balance
//
// **It starts badly set**: excitation too strong (1.2 mV) and inhibition too weak (1.5 mV). Inhibition learns (`istdp`)
// and excitation is scaled, both toward 4 Hz. Compare the first seconds with those after 50 s."""),
}
KICK = """# @doc[start]
# # A kick in the middle
#
# Input from outside as in `outside`, and every 307 ms one event of 20 mV for each excitatory cell within 0.15 mm of the middle
# (about 75 cells), from 1 s on. The cells around them fire more for some 4 ms, then fall silent for about 25 ms.
# @doc[end]
#
# Written by code/networks.py.
"""


PATTERN = """# @doc[start]
# # A pattern that runs right
#
# Input from outside as in `outside`. Every 500 ms, up to 60 s, five spots in a row (0.3 mm apart) are kicked from left to right, 15 ms
# apart, each three times within 10 ms. After that only the middle spot is kicked. With `network-timing` the synapses
# that run left between the spots are gone by then, and the spot on the left hardly answers.
# @doc[end]
#
# Written by code/networks.py.
"""


GROUPS = """# @doc[start]
# # Two groups, then half of one
#
# Input from outside as in `outside`. Two groups of 150 excitatory cells, mixed in the middle of the sheet, are activated in turn every
# 500 ms, up to 59.5 s: extra input for 100 ms, so that they fire at about 70 Hz. From 61 s on only half of the first group gets it, every
# 500 ms. With `network-timing` the other half then fires along.
# @doc[end]
#
# Written by code/networks.py.
"""


TURNS = """# @doc[start]
# # Two groups learn, then nothing
#
# Input from outside as in `outside`. Two groups of 300 excitatory cells, mixed in the middle of the sheet, are activated in turn every
# 500 ms, up to 35.5 s, strongly: extra input for 100 ms, so that they fire at about 100 Hz. After that nothing activates them. With
# `network-turns` they then light up by themselves and take turns.
# @doc[end]
#
# Written by code/networks.py.
"""


VIEW = """# The groups of `turns` in color. Written by code/networks.py.
#
# A and B are activated in turn for 36 s. C is a control from the same place that never is. The cells of a group are scattered over the
# populations exc0 to exc7, so their names are listed.

name = "Two groups and a control"
window_s = 10
legend = true

[stream]
buffer_ms = 50
update_ms = 50
keep_s = 60
cadence = true
"""


def turns_view():
    """The view for `turns`: rates, spikes and places of the groups. For networks with and without the populations exc0 to exc7."""
    plain, own = ({k: g for k, g in zip("ABC", three(spread))} for spread in (0, 3))
    text = VIEW
    for k, color in (("A", "#1f5fb4"), ("B", "#e07b1f"), ("C", "#2ca05a")):
        text += f'\n[[group]]\nname = "{k}"\nregex = "^({"|".join(plain[k] + own[k])})$"\ncolor = "{color}"\n'
    text += '\n[[style]]\nregex = "^inh"\ncolor = "#d62728"\n'
    text += '\n[[chart]]\ntype = "rate"\ntitle = "Rate of the groups (Hz per neuron)"\ngroup_by = "regex"\ngroups = ["A", "B", "C"]\naggregate = "mean"\nbin_ms = 50\n'
    rows = [n for g in (own, plain) for k in "ABC" for n in g[k][:60]]
    text += '\n[[chart]]\ntype = "raster"\ntitle = "60 cells of each group"\nbands = true\nmax_rows = 180\n\n[chart.neurons]\nnames = [' + ", ".join(f'"{n}"' for n in rows) + "]\n"
    return text + '\n[[chart]]\ntype = "network3d"\ncolor_by = "style"\n'


def three(spread):
    """The groups A, B and C (what is left near the middle) of the section on learned groups, by name."""
    near = np.random.default_rng(1).permutation(around(spread, 1000, studies.GROUP_RADIUS)).tolist()
    n = studies.BIG
    return near[:n], near[n:2 * n], near[2 * n:]


def two_groups(spread, n=studies.GROUP_SIZE):
    """The groups A and B of studies.groups, by name."""
    near = np.random.default_rng(1).permutation(around(spread, 1000, studies.GROUP_RADIUS))
    return near[:n].tolist(), near[n:2 * n].tolist()


def around(spread, x, radius):
    """Names of the excitatory cells within a radius (um) of a place on the middle line."""
    with tempfile.TemporaryDirectory() as work:
        _, _, xy, _ = S.run(work, "positions", .001, spread=spread)
    far = np.hypot(xy["x"] - x, xy["y"] - S.SIDE / 2)[:S.N_EXC]
    return [S.name(i, spread) for i in np.where(far < radius)[0]]


if __name__ == "__main__":
    outside = open(os.path.join(S.HERE, "..", "outside.inputs.toml")).read()
    with open(os.path.join(S.HERE, "..", "kick.inputs.toml"), "w") as f:
        # The names of both kinds of network, with and without groups.
        f.write(KICK + outside[outside.index("# @doc[end]") + 11:] + "\n" + S.kick_source(around(0, 1000, 150) + around(3, 1000, 150), 1000 + 307 * np.arange(60), 20))
    with open(os.path.join(S.HERE, "..", "pattern.inputs.toml"), "w") as f:
        f.write(PATTERN + outside[outside.index("# @doc[end]") + 11:])
        for k, x in enumerate(studies.SPOTS):
            times = np.sort(np.add.outer(500 * np.arange(1, 119), studies.BURST).ravel()) + studies.BURST_STEP * k
            if x == 1000:
                times = np.append(times, 61000 + 307 * np.arange(40))
            f.write("\n" + S.kick_source(around(0, x, 110) + around(3, x, 110), times, 30, k + 1))
    with open(os.path.join(S.HERE, "..", "groups.inputs.toml"), "w") as f:
        a, b = (x + y for x, y in zip(two_groups(0), two_groups(3)))
        w, n = studies.WAKE, studies.GROUP_SIZE // 2
        half = "|".join(a[:n] + a[2 * n:3 * n])
        f.write(GROUPS + outside[outside.index("# @doc[end]") + 11:] + "\n" + S.trials_source({"A": a, "B": b}, 59, **w))
        for k in range(10):
            f.write(f'\n[[source]]\nname = "half of A {k + 1}"\nkind = "poisson"\nneurons = {{ regex = "^({half})$" }}\n'
                    f'hz = {w["hz"]}\nmv = {w["mv"]}\nstart = "{61000 + 500 * k} ms"\nduration = "{w["ms"]} ms"\n')
    with open(os.path.join(S.HERE, "..", "turns.inputs.toml"), "w") as f:
        a, b = (x + y for x, y in zip(two_groups(0, studies.BIG), two_groups(3, studies.BIG)))
        _, _, _, hz, seconds, _ = studies.LESSONS["slow-l"]
        f.write(TURNS + outside[outside.index("# @doc[end]") + 11:] + "\n" + S.trials_source({"A": a, "B": b}, seconds - 1, **dict(studies.WAKE, hz=hz)))
    with open(os.path.join(S.HERE, "..", "views", "turns.view.toml"), "w") as f:
        f.write(turns_view())
    for name, (k, doc) in NETWORKS.items():
        with open(os.path.join(S.HERE, "..", f"network-{name}.boo"), "w") as f:
            f.write(f"// @doc[start]\n{doc}\n{COMMON}\n// @doc[end]\n//\n// Written by code/networks.py.\n{S.network(**k)}")
