"""Writes the project's networks, kick.inputs.toml and pattern.inputs.toml: python3 networks.py"""
import os
import tempfile

import numpy as np

import sheet as S
import studies

COMMON = """//
// 4000 excitatory and 1000 inhibitory cells at random places in a sheet of 2 x 2 x 0.1 mm. Each cell listens to about 180
// excitatory and 45 inhibitory cells within 0.5 mm, more of them nearby. Half of all transmissions fail. A cell needs input
// from outside to fire: use `outside`, `kick` or `pattern`."""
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
    for name, (k, doc) in NETWORKS.items():
        with open(os.path.join(S.HERE, "..", f"network-{name}.boo"), "w") as f:
            f.write(f"// @doc[start]\n{doc}\n{COMMON}\n// @doc[end]\n//\n// Written by code/networks.py.\n{S.network(**k)}")
