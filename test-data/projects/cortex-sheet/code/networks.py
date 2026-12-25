"""Writes the project's networks and kick.inputs.toml: python3 networks.py"""
import os
import tempfile

import numpy as np

import sheet as S

COMMON = """//
// 4000 excitatory and 1000 inhibitory cells at random places in a sheet of 2 x 2 x 0.1 mm. Each cell listens to about 180
// excitatory and 45 inhibitory cells within 0.5 mm, more of them nearby. Half of all transmissions fail. A cell needs input
// from outside to fire: use `outside` or `kick`."""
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


def middle(spread):
    """Names of the excitatory cells within 0.15 mm of the middle."""
    with tempfile.TemporaryDirectory() as work:
        _, _, xy, _ = S.run(work, "positions", .001, spread=spread)
    far = np.hypot(xy["x"] - S.SIDE / 2, xy["y"] - S.SIDE / 2)[:S.N_EXC]
    return [S.name(i, spread) for i in np.where(far < 150)[0]]


if __name__ == "__main__":
    outside = open(os.path.join(S.HERE, "..", "outside.inputs.toml")).read()
    with open(os.path.join(S.HERE, "..", "kick.inputs.toml"), "w") as f:
        # The names of both kinds of network, with and without groups.
        f.write(KICK + outside[outside.index("# @doc[end]") + 11:] + "\n" + S.kick_source(middle(0) + middle(3), 1000 + 307 * np.arange(60), 20))
    for name, (k, doc) in NETWORKS.items():
        with open(os.path.join(S.HERE, "..", f"network-{name}.boo"), "w") as f:
            f.write(f"// @doc[start]\n{doc}\n{COMMON}\n// @doc[end]\n//\n// Written by code/networks.py.\n{S.network(**k)}")
