"""Why do two waves lock a third of a lap apart? Predicts it from the inhibition that a single wave leaves behind.

  python3 code/third.py PART [WORK_DIR] > docs/data/third-PART.txt      PART: drift, delays, sizes, limit,
                                                                          predict, count

The model. A wave that passes a column at time 0 makes inhibition arrive there at various later times: from the column's
own interneuron as each column in turn drives it. trail(s) is how far that holds a cell of the column down at time s. It
is computed from the spikes of a run with ONE wave. A second wave that follows d later is slowed by trail(d); the first
one, which follows the second by lap - d, by trail(lap - d). So the gap changes, per lap, by

    push(d) = a * (trail(d) - trail(lap - d))

Gaps where push falls through zero are stable. Only `a` (ms per mV and lap) is fitted, and it doesn't move those gaps.
How many waves fit (limit, predict, count): the trails of all waves, its own included, add up to a wave's hold-down. A
wave dies when that exceeds LIMIT, which is measured with ONE wave by turning its own inhibition up (`limit`).

All runs have learning off, so the weights stay equal. Rings can have any number of columns, 47 mm apart.
"""
import math
import os
import re
import shutil
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor

import numpy as np
import pyarrow as pa
from pyarrow import ipc

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import inhibition as I  # noqa: E402

LIMIT = 0.95  # mV; `limit`: with no extra delay a wave survives 0.82 and dies at 1.09
RANGE = (0.7, 1.1)  # with other delays the limit is somewhat different
FACTOR = 2.2  # a in push, ms per mV and lap, from `drift`

CHORD = 2 * 40 * math.sin(math.pi / 5)  # mm between neighboring columns


def ring(n, g=1, extra=0):
    """An even ring of n columns, with lateral inhibition."""
    text = I.network("lateral", g, 0, 1, extra=extra)
    r = CHORD / 2 / math.sin(math.pi / n)

    def section(name, lines):
        nonlocal text
        i = text.index("\n" + name + "=[") + len(name) + 3
        text = text[:i] + "\n" + "\n".join("    " + x for x in lines) + text[text.index("\n]", i):]
    at = [f"r={r:.4f} mm, phi={2 * math.pi * c / n:.5f} rad" for c in range(n)]
    section("neurons", [f"(name=hidden-{c + 1}0{z + 1}, type=hidden, position=({at[c]}, z={10 * z} mm))," for c in range(n)
                        for z in range(5)] + [f"(name=inh-{c + 1}, type=inh, position=({at[c]}, z=20 mm))," for c in range(n)])
    cell = lambda c: f"hidden-{{{c}01:{c}05:1}}"  # noqa: E731
    section("connections", [x for c in range(1, n + 1) for x in (
        f"(from={cell(c)}, to={cell(c % n + 1)}, type=stdp, weight=2.5),",
        f"(from={cell(c)}, to=inh-{{1:{n}:1}}, type=to_inh),", f"(from=inh-{c}, to={cell(c)}, type=from_inh),")])
    return text


def run(work, name, seconds, starts, n=5, sim=1, **net):
    """Spikes as (time in ms, column, row); the interneurons are row 5."""
    p = os.path.join(work, name)
    open(p + ".boo", "w").write(ring(n, **net))
    open(p + ".inputs.toml", "w").write("".join(
        f'[[source]]\nname = "volley{k}"\nkind = "periodic"\nneurons = {{ prefix = "hidden-10" }}\nstart = "{x:.1f} ms"\n'
        f'duration = "1 ms"\nperiod = "1 ms"\nmv = 6\n\n' for k, x in enumerate(starts)))
    r = subprocess.run([I.ENGINE, "run", p + ".boo", "--inputs", p + ".inputs.toml", "--for", f"{seconds}s", "--seed", str(sim),
                        "--shards", "1", "--record", p, "-q", "--no-weights", "--freeze-plasticity"], capture_output=True, text=True)
    if r.returncode:
        raise RuntimeError(r.stderr[-800:])
    nt = ipc.open_file(pa.memory_map(os.path.join(p, "neurons.arrow"))).read_all()
    where = {}
    for i, nm in zip(nt.column("neuron").to_pylist(), nt.column("name").to_pylist()):
        m = re.fullmatch(r"hidden-(\d)0(\d)", nm)
        where[i] = (int(m[1]) - 1, int(m[2]) - 1) if m else (int(nm[4:]) - 1, 5)
    ids = np.array(sorted(where), dtype=np.uint64)
    place = np.array([where[int(i)] for i in ids])
    s = ipc.open_stream(pa.memory_map(os.path.join(p, "spikes.arrows"))).read_all()
    k = np.searchsorted(ids, np.asarray(s.column("neuron")).astype(np.uint64))
    t = np.asarray(s.column("t_ns")) / 1e6
    shutil.rmtree(p)
    return t, place[k, 0], place[k, 1]


def volleys(t, col, row, c=0):
    x = np.sort(t[(col == c) & (row < 5)])
    return np.array([v.mean() for v in np.split(x, np.where(np.diff(x) > 12)[0] + 1) if len(v)])


def trail(work, n=5, g=1, tau=8.0, tau_m=20.0, step=0.25):
    """(lap, f): f(extra) gives the trail in mV (positive = held down) on a grid of `step` ms over one lap, if inhibition
    came `extra` ms later. From a run with one wave, averaged over cells and laps."""
    t, col, row = run(work, f"one-{n}-{g}", 20, [0], n, g=g)
    lap = np.diff(volleys(t, col, row)).mean()
    grid = np.arange(0, lap, step)
    arrivals = []  # (time after the column's volley, row)
    for c in range(n):
        v = volleys(t, col, row, c)
        v = v[(v > 5000) & (v < 15000)]
        s = t[(col == c) & (row == 5)]
        for x in v:
            for y in s[(s >= x) & (s < x + lap)] - x:
                arrivals += [(y + 1 + abs(10 * z - 20), 1 / len(v) / n / 5) for z in range(5)]

    def f(extra=0):
        out = np.zeros(len(grid))
        cur = 0.0
        hits = np.zeros(len(grid))
        for y, share in arrivals:
            hits[int(((y + extra) % lap) / step) % len(grid)] += share
        u = 0.0
        for rep in range(4):  # go round until periodic
            for i in range(len(grid)):
                cur = cur * math.exp(-step / tau) + hits[i] * g / tau
                u = u * math.exp(-step / tau_m) + cur * step
                if grid[i] < 20:  # held at rest during the refractory period
                    u = 0.0
                out[i] = u
        return grid, out
    return lap, f


def push(grid, tr, lap):
    """trail(d) - trail(lap - d) for every gap d."""
    return tr - np.interp(lap - grid, grid, tr)


def stable(grid, p, lap, low=22):
    """The stable gaps up to half a lap, with how fast push falls there."""
    out = []
    for i in range(1, len(grid)):
        if low < grid[i] <= lap / 2 + 1 and p[i - 1] > 0 >= p[i]:
            out.append(round(float(grid[i])))
    return out


def gaps(t, col, row, a, b):
    """The gap from wave 1 to wave 2 (ms), averaged between a and b (ms); None unless exactly two waves."""
    v = volleys(t, col, row)
    v = v[(v >= a) & (v < b)]
    d = np.diff(v)
    if len(d) < 4:
        return None
    return d


def many(work, jobs, f):
    with ThreadPoolExecutor(4) as ex:
        return list(ex.map(lambda k: f(*run(work, f"r{k}", **jobs[k])), range(len(jobs))))


def last_gap(lap, seconds):
    def f(t, col, row):
        d = gaps(t, col, row, (seconds - 10) * 1000, seconds * 1000)
        if d is None:
            return "0w"
        waves = lap / d.mean()
        if not 1.6 < waves < 2.4:
            return f"{waves:.0f}w"
        return f"{np.minimum(d[:-1], d[1:]).mean():.0f}"
    return f


def show(xs):
    return " ".join(str(x) for x in xs) or "-"


def drift(work):
    """How fast does the gap change at each gap? First 3 s, 12 seeds; and the model's push with its one fitted factor."""
    lap, f = trail(work)
    grid, tr = f(0)
    p = push(grid, tr, lap)
    starts = list(range(25, 126, 5))
    jobs = [dict(seconds=4, starts=(0, d), sim=s) for d in starts for s in range(1, 13)]

    def slope(t, col, row):
        v = volleys(t, col, row)
        v = v[v < 3300]
        if len(v) < 24:
            return None
        g = v[1:24:2] - v[0:24:2]  # wave 2 minus wave 1, lap by lap
        k = np.arange(len(g))
        return np.polyfit(k, g, 1)[0], g.mean()
    res = many(work, jobs, slope)
    rows = []
    for i in range(0, len(jobs), 12):
        x = np.array([r for r in res[i:i + 12] if r])
        if len(x) > 5:
            q = np.percentile(x[:, 0], [25, 50, 75])
            rows.append((np.median(x[:, 1]), q[1], q[0], q[2], len(x)))
    m = np.interp([r[0] for r in rows], grid, p)
    y = np.array([r[1] for r in rows])
    a = (m * y).sum() / (m * m).sum()
    print(f"# lap {lap:.1f} ms; fitted a = {a:.2f} ms per mV and lap; correlation of model and runs {np.corrcoef(m, y)[0, 1]:.3f}")
    print("# mean_gap_ms | change per lap in the runs (ms): median, quartiles, runs | change per lap in the model")
    for r, x in zip(rows, m):
        print(f"{r[0]:.1f} | {r[1]:.2f} {r[2]:.2f} {r[3]:.2f} {r[4]} | {a * x:.2f}")
    print("# the trail of one wave: time after it passes (ms), mV held down")
    for i in range(0, len(grid), 8):
        print(f"trail {grid[i]:.0f} {tr[i]:.3f}")


def delays(work):
    """Inhibition delayed by up to 120 ms: the stable gaps in the model, and where runs of 60 s end."""
    lap, f = trail(work)
    xs = list(range(0, 121, 10))
    starts = (40, 60, 85, 105, 120)
    jobs = [dict(seconds=60, starts=(0, d), extra=x, sim=s) for x in xs for d in starts for s in (1, 2, 3)]
    res = many(work, jobs, last_gap(lap, 60))
    print("# extra_delay_ms | stable gaps in the model | gap after 60 s, started at " + ", ".join(map(str, starts))
          + " ms, 3 seeds each ('Nw': N waves left)")
    for i, x in enumerate(xs):
        grid, tr = f(x)
        r = res[i * 15:i * 15 + 15]
        print(x, "|", show(stable(grid, push(grid, tr, lap), lap)), "|", " , ".join(" ".join(r[k:k + 3]) for k in range(0, 15, 3)))


def sizes(work):
    """Rings of 3-9 columns: the stable gaps in the model, and where runs of 90 s end."""
    print("# columns lap_ms | stable gaps in the model | gap at the start: gap after 90 s, 3 seeds ('Nw': N waves left)")
    for n in range(3, 10):
        lap, f = trail(work, n)
        grid, tr = f(0)
        starts = [round(x) for x in np.arange(35, lap / 2 + 1, 15)]
        jobs = [dict(seconds=90, starts=(0, d), n=n, sim=s) for d in starts for s in (1, 2, 3)]
        r = many(work, jobs, last_gap(lap, 90))
        print(n, round(lap), "|", show(stable(grid, push(grid, tr, lap), lap)), "|",
              ", ".join(f"{d}: " + " ".join(r[3 * k:3 * k + 3]) for k, d in enumerate(starts)), flush=True)



def limit(work):
    """How much of its own inhibition does a single wave survive? 60 s, 8 seeds."""
    lap, f = trail(work)
    gs, xs = (0.5, 1, 1.5, 1.75, 2, 2.5, 3, 3.3), (0, 20, 60, 100)
    jobs = [dict(seconds=60, starts=(0,), g=g, extra=x, sim=s) for x in xs for g in gs for s in range(1, 9)]
    res = many(work, jobs, lambda t, c, r: t[r < 5].max() / 1000)
    print("# extra_delay_ms g_mv | hold-down by its own trail (mV) | alive after 60 s, of 8")
    for i in range(0, len(jobs), 8):
        j = jobs[i]
        print(j["extra"], j["g"], f"| {j['g'] * f(j['extra'])[1][-1]:.2f} |", sum(x > 59 for x in res[i:i + 8]))


def settle(grid, tr, lap, k, top, laps=800, seed=0):
    """The model with k waves, started evenly: they push each other, and the most held-down one dies while above `top`."""
    rng = np.random.default_rng(seed)
    at = lap * np.arange(k) / k + rng.normal(0, 1, k)
    for _ in range(laps):
        while len(at):
            behind = (at[:, None] - at[None, :]) % lap  # how long after wave j wave i comes
            hold = np.interp(behind, grid, tr)
            np.fill_diagonal(hold, tr[-1])
            hold = hold.sum(1)
            np.fill_diagonal(behind, lap)
            close = behind.min(1) < 20  # still refractory
            if not (close.any() or hold.max() > top):
                break
            at = np.delete(at, np.argmax(hold + 100 * close))
        if not len(at):
            break
        at = at + FACTOR * hold + rng.normal(0, 0.3, len(at))
    return len(at)


CASES = [(5, g) for g in (0.125, 0.25, 0.5, 0.75, 1, 1.5, 2)] + [(n, 1) for n in (3, 4, 6, 7, 8, 9)]


def most(n):
    """The most waves tried in a ring of n columns: one every 25 ms or more."""
    return 2 * n


def predict(work):
    """What is left of 1, 2, ... waves in the model."""
    print("# columns g_mv | limit_mv: waves left of 1, 2, ... started (rounded mean of 5 runs of the model)")
    for n, g in CASES:
        lap, f = trail(work, n)
        grid, tr = f(0)
        print(n, g, "|", " ; ".join(f"{top}: " + " ".join(
            f"{np.mean([settle(grid, g * tr, lap, k, top, seed=s) for s in range(5)]):.0f}" for k in range(1, most(n) + 1))
            for top in (RANGE[0], LIMIT, RANGE[1])), flush=True)


def count(work):
    """What is left of 1, 2, ... waves in runs of 100 s, 5 seeds."""
    print("# columns g_mv waves_started | waves left, 5 seeds")
    for n, g in CASES:
        lap = trail(work, n)[0]

        def left(t, c, r):
            return (t[r < 5] > 90000).sum() / 5 / n / 10000 * lap
        jobs = [dict(seconds=100, starts=[lap * i / k for i in range(k)], n=n, g=g, sim=s) for k in range(1, most(n) + 1)
                for s in range(1, 6)]
        res = many(work, jobs, left)
        for i in range(0, len(jobs), 5):
            print(n, g, i // 5 + 1, "|", *(f"{x:.1f}" for x in res[i:i + 5]), flush=True)


if __name__ == "__main__":
    {"drift": drift, "delays": delays, "sizes": sizes, "limit": limit, "predict": predict, "count": count}[sys.argv[1]](sys.argv[2] if len(sys.argv) > 2 else tempfile.mkdtemp())
