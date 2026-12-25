"""Writes the project's networks: python3 networks.py"""
import os

import sheet as S

COMMON = """//
// 4000 excitatory and 1000 inhibitory cells at random places in a sheet of 2 x 2 x 0.1 mm. Each cell listens to about 180
// excitatory and 45 inhibitory cells within 0.5 mm, more of them nearby. Half of all transmissions fail. A cell needs input
// from outside to fire: use `outside`."""
NETWORKS = {
    "irregular": (dict(ee=.6, ei=2, ie=5, ii=2.5), """// # Sheet, irregular firing
//
// **Weak excitation between the excitatory cells (0.6 mV).** They fire about 3 times a second at irregular times, and
// hardly together."""),
    "waves": (dict(ee=.9, ei=2, ie=5, ii=2.5), """// # Sheet near the border
//
// **Excitation between the excitatory cells is 0.9 mV**, just below where the sheet starts to fire together. Bursts of
// firing arise in places and involve part of the sheet."""),
    "bursts": (dict(ee=1.2, ei=2, ie=5, ii=2.5), """// # Sheet, bursts
//
// **Strong excitation between the excitatory cells (1.2 mV).** The whole sheet fires together, over and over."""),
    "learning": (dict(ee=1.2, ei=2, ie=1.5, ii=2.5, istdp=(4, .1), scaling=(4, 20)), """// # Sheet that learns its balance
//
// **It starts badly set**: excitation too strong (1.2 mV) and inhibition too weak (1.5 mV). Inhibition learns (`istdp`)
// and excitation is scaled, both toward 4 Hz. Compare the first seconds with those after 50 s."""),
}
if __name__ == "__main__":
    for name, (k, doc) in NETWORKS.items():
        with open(os.path.join(S.HERE, "..", f"network-{name}.boo"), "w") as f:
            f.write(f"// @doc[start]\n{doc}\n{COMMON}\n// @doc[end]\n//\n// Written by code/networks.py.\n{S.network(**k)}")
