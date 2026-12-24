"""How many waves fit? A model that knows the inhibition of ONE wave, and adds it up for any number of waves.

  python3 code/how_many.py PART [WORK_DIR] > docs/data/how-many-PART.txt      PART: single, model, fresh, runs, spikes, fading

The interneurons aren't simulated. Every wave that passes a column makes that column's interneuron fire at the same later
times as in a run with a single wave; with several waves, those spikes are simply put together. The excitatory cells
follow the rules in the network file: threshold, leak, refractory period, rise time, membrane noise, distances. Nothing is
fitted. Compare `model` with the runs in docs/data/third-count.txt, and `fresh` with `runs`: other delays and strengths,
for which the model was run before the network. Needs numba.
"""
import os
import sys
import tempfile

import numpy as np
from numba import njit

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import third as T  # noqa: E402


def library(work, n, g=1, first=5000, last=15000):
    """(lap, times): interneuron spikes in the lap after a wave passes, for each of many passages in a one-wave run."""
    t, col, row = T.run(work, f"lib-{n}-{g}", 20, [0], n, g=g)
    lap = np.diff(T.volleys(t, col, row)).mean()
    out = []
    for c in range(n):
        s = t[(col == c) & (row == 5)]
        for x in T.volleys(t, col, row, c):
            if first < x < last:
                out.append(np.sort(s[(s >= x) & (s < x + lap)] - x))
    times = np.full((len(out), max(map(len, out))), np.nan)
    for i, x in enumerate(out):
        times[i, :len(x)] = x
    return lap, times


@njit(cache=False)
def model(starts, n, g, extra, times, chord, seconds, seed, fading=False):
    """Waves left at the end. fading: a volley with fewer cells makes fewer interneuron spikes, and a wave that has died
    makes none from 80 ms on (the longest delay between columns). Otherwise every volley counts in full, for a lap."""
    np.random.seed(seed)
    k, size = len(starts), 4096
    u, cur = np.zeros((n, 5)), np.zeros((n, 5))
    seen, fired = np.zeros((n, 5)), np.full((n, 5), -1e9)
    q, head, tail = np.zeros((n, size)), np.zeros((n, 5), np.int64), np.zeros(n, np.int64)  # interneuron spikes, sorted
    whose, died = np.zeros((n, size), np.int64), np.full(k, np.inf)
    out = np.full((k, n, 5), np.nan)  # each wave's latest firing times, by column
    at, when, alive = np.zeros(k, np.int64), starts.copy(), np.ones(k, np.bool_)
    for w in range(k):
        out[w, 0, :] = starts[w]
    first = np.ones(k, np.bool_)
    ex = np.zeros(5)
    while alive.any():
        w = -1
        for i in range(k):  # the volley that comes next
            if alive[i] and (w < 0 or when[i] < when[w]):
                w = i
        if when[w] > seconds * 1000:
            break
        a = at[w]
        c = a if first[w] else (a + 1) % n
        if first[w]:
            for z in range(5):
                fired[c, z], u[c, z], seen[c, z] = out[w, c, z], 0.0, out[w, c, z]
            new = out[w, c].copy()
            first[w] = False
        else:
            new = np.full(5, np.nan)
            for z in range(5):
                m = 0
                for y in range(5):
                    if not np.isnan(out[w, a, y]):
                        ex[m] = out[w, a, y] + 0.5 + np.sqrt(chord ** 2 + (10.0 * (z - y)) ** 2)
                        m += 1
                e = np.sort(ex[:m])
                i = 0
                reach = 1 + extra + abs(10 * z - 20)
                while i < m:
                    inh = q[c, head[c, z] % size] + reach if head[c, z] < tail[c] else np.inf
                    now = min(inh, e[i])
                    dt = max(now - seen[c, z], 0.0)
                    now = max(now, seen[c, z])
                    dm, ds = np.exp(-dt / 20), np.exp(-dt / 8)
                    v = u[c, z] * dm + cur[c, z] * (ds - dm) / (1 / 20 - 1 / 8)
                    v += np.random.normal() * 0.1 * np.sqrt(20 / 2 * (1 - dm * dm))
                    v = max(v, -3.3)
                    cur[c, z] *= ds
                    seen[c, z] = now
                    rest = now - fired[c, z] - 20
                    if inh <= e[i]:
                        spike = head[c, z] % size
                        head[c, z] += 1
                        if not (fading and q[c, spike] > died[whose[c, spike]] + 80):
                            cur[c, z] += (-3.3 - v) * min(g / 3.3, 1.0) / 8
                        u[c, z] = v if rest > 0 else 0.0
                        continue
                    i += 1
                    if rest <= 0:
                        u[c, z] = 0.0
                        continue
                    u[c, z] = v + 2.5
                    if v + 2.5 - 0.08 / rest >= 5:
                        new[z] = now + 2 * (min(v + 2.5, 5.0) - v) / 5
                        fired[c, z], u[c, z] = now, 0.0
        out[w, c, :] = new
        live = new[~np.isnan(new)]
        if len(live) == 0:
            alive[w], died[w] = False, when[w]
            continue
        mean = live.mean()
        at[w], when[w] = c, mean
        for x in times[np.random.randint(len(times))]:  # queue this wave's interneuron spikes, in order
            if np.isnan(x):
                break
            if fading and np.random.random() > len(live) / 5:
                continue
            j = tail[c]
            while j > head[c].max() and q[c, (j - 1) % size] > mean + x:
                q[c, j % size], whose[c, j % size] = q[c, (j - 1) % size], whose[c, (j - 1) % size]
                j -= 1
            q[c, j % size], whose[c, j % size] = mean + x, w
            tail[c] += 1
    return alive.sum()


def settle(n, lap, times, k, g, extra=0, seconds=100, seeds=5, fading=False):
    starts = lap * np.arange(k) / k
    return [int(model(starts, n, g, extra, times, T.CHORD, seconds, s, fading)) for s in range(1, seeds + 1)]


def single(work):
    """A check on the model: does one wave travel at the right speed, and die at the right strength? 60 s, 8 seeds."""
    lap, times = library(work, 5)
    print("# extra_delay_ms g_mv | alive after 60 s, of 8")
    for x in (0, 20, 60, 100):
        for g in (0.5, 1, 1.5, 1.75, 2, 2.5, 3, 3.3):
            print(x, g, "|", sum(settle(5, lap, times, 1, g, x, 60, 8)))


def table(work):
    """What is left of 1, 2, ... waves after 100 s, 5 seeds."""
    print("# columns g_mv waves_started | waves left, 5 seeds")
    for n, g in T.CASES:
        lap, times = library(work, n)
        for k in range(1, T.most(n) + 1):
            print(n, g, k, "|", *settle(n, lap, times, k, g), flush=True)


FRESH = [(5, 1, 20), (5, 1, 40), (5, 1, 60), (5, 1, 80), (5, 1, 100), (5, 0.35, 0), (5, 1.25, 0), (6, 0.5, 0), (8, 0.5, 0)]


def fresh(work):
    """The model for cases that hadn't been run."""
    print("# columns g_mv extra_delay_ms waves_started | waves left, 5 seeds")
    for n, g, x in FRESH:
        lap, times = library(work, n)
        for k in range(1, T.most(n) + 1):
            print(n, g, x, k, "|", *settle(n, lap, times, k, g, x), flush=True)


def runs(work):
    """The network itself in the same cases."""
    print("# columns g_mv extra_delay_ms waves_started | waves left, 5 seeds")
    for n, g, x in FRESH:
        lap = library(work, n)[0]
        jobs = [dict(seconds=100, starts=[lap * i / k for i in range(k)], n=n, g=g, extra=x, sim=s)
                for k in range(1, T.most(n) + 1) for s in range(1, 6)]
        res = T.many(work, jobs, lambda t, c, r: (t[r < 5] > 90000).sum() / 5 / n / 10000 * lap)
        for i in range(0, len(jobs), 5):
            print(n, g, x, i // 5 + 1, "|", *(f"{y:.1f}" for y in res[i:i + 5]), flush=True)


def fading(work):
    """`model` and `fresh` again with weaker inhibition from waves that lose cells or die (added after seeing the runs)."""
    print("# columns g_mv extra_delay_ms waves_started | waves left, 5 seeds")
    for n, g, x in [(n, g, 0) for n, g in T.CASES] + FRESH:
        lap, times = library(work, n)
        for k in range(1, T.most(n) + 1):
            print(n, g, x, k, "|", *settle(n, lap, times, k, g, x, fading=True), flush=True)


def spikes(work):
    """Do the interneuron spikes of several waves add up? Five columns, almost no inhibition, so all waves survive."""
    print("# waves | interneuron spikes per lap and interneuron, and per wave")
    lap = library(work, 5)[0]
    jobs = [dict(seconds=10, starts=[lap * i / k for i in range(k)], g=0.01, sim=1) for k in range(1, 9)]
    for k, (t, c, r) in enumerate(T.many(work, jobs, lambda *x: x), 1):
        late = t > 2000
        volleys = (late & (r < 5)).sum() / 25  # one per wave and lap
        x = (late & (r == 5)).sum() / 5
        print(k, f"| {x / volleys * k:.1f} {x / volleys:.2f}")


if __name__ == "__main__":
    {"single": single, "model": table, "fresh": fresh, "runs": runs, "spikes": spikes, "fading": fading}[sys.argv[1]](sys.argv[2] if len(sys.argv) > 2 else tempfile.mkdtemp())
