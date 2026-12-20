"""Rasters of the ring-attractor runs: python code/plot_runs.py OUT.png NAME=RUN_DIR [NAME=RUN_DIR ...]

One panel per run: every state cell (state 0 at the bottom), coloured by state, with the shift cells (cw above, ccw
below the states) and the inhibitory pool on top. Needs pyarrow, numpy and matplotlib.
"""
import re
import sys

import matplotlib
import numpy as np
import pyarrow as pa
import pyarrow.ipc

matplotlib.use("Agg")
import matplotlib.pyplot as plt  # noqa: E402


def load(run):
    neurons = pa.ipc.open_file(f"{run}/neurons.arrow").read_all().to_pydict()
    with pa.ipc.open_stream(f"{run}/spikes.arrows") as r:
        spikes = r.read_all()
    return dict(zip(neurons["neuron"], neurons["name"])), spikes["t_ns"].to_numpy() / 1e9, spikes["neuron"].to_numpy()


def rows(names):
    """Each drawn neuron's row and colour key: ccw cells, the states, cw cells, inh, from the bottom."""
    order = {"ccw": 0, "state": 1, "cw": 2, "inh": 3}
    keyed = []
    for nid, name in names.items():
        m = re.match(r"^(state|cw|ccw|inh)(\d*)-(\d+)$", name)
        if m:
            kind, group, cell = m.group(1), int(m.group(2) or 0), int(m.group(3))
            keyed.append(((order[kind], group, cell), nid, kind, group))
    keyed.sort()
    return {nid: (row, kind, group) for row, (_, nid, kind, group) in enumerate(keyed)}


def main():
    out, runs = sys.argv[1], [a.split("=", 1) for a in sys.argv[2:]]
    fig, axes = plt.subplots(len(runs), 1, figsize=(11, 3.2 * len(runs)), sharex=True)
    cmap = plt.get_cmap("hsv")
    for ax, (title, run) in zip(np.atleast_1d(axes), runs):
        names, t, nid = load(run)
        layout = rows(names)
        n_states = 1 + max(g for _, k, g in layout.values() if k == "state")
        keep = np.array([n in layout for n in nid])
        t, nid = t[keep], nid[keep]
        y = np.array([layout[n][0] for n in nid])
        colour = [cmap(layout[n][2] / n_states) if layout[n][1] == "state" else (0.55, 0.55, 0.55) for n in nid]
        ax.scatter(t, y, s=0.6, c=colour, marker="|", linewidths=0.6)
        state_rows = [r for r, k, _ in layout.values() if k == "state"]
        ax.axhspan(min(state_rows) - 0.5, max(state_rows) + 0.5, color="0.96", zorder=-1)
        per = len(state_rows) // n_states
        ax.set_yticks([min(state_rows) + per * (k + 0.5) for k in range(n_states)], [f"{k}" for k in range(n_states)])
        ax.set_ylabel("state")
        ax.set_title(title, loc="left", fontsize=10)
        ax.set_ylim(-1, len(layout))
    np.atleast_1d(axes)[-1].set_xlabel("time (s)")
    fig.tight_layout()
    fig.savefig(out, dpi=130)


if __name__ == "__main__":
    main()
