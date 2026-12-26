"""Step 9 measures as differences (cue - no cue), with seeds as the unit (docs/notes.md, "Phase 1: honest measures").

    python honest_stats.py SPEC [compare="LABEL1 vs LABEL2",...] [csv=FILE]

SPEC lists recordings as comma-separated LABEL:JSON:RUN entries, as in step9b_figures.py: repeat a LABEL for each
seed, and list the seeds in the same order under every label, so that compare= can pair them (a test-only variant
run on the same weights, or a network trained on the same seed).

For each recording, every measure is the mean over cue-to-A trials minus the mean over no-cue trials:

    dA+     the cued part of A, during the cue (Hz)
    dA-     the uncued part of A, during the cue (Hz): completion, in extra spikes and not as a ratio
    drest   the cells outside the assemblies, during the cue (Hz)
    dB1     B's answer to the first pulse (spikes per cell)
    dC2     C's answer to the second pulse (spikes per cell): in a pause test, C's answer after the pause

and, for reference, the ratios the notes used before: completion (uncued - rest) / (cued - rest) during the cue to
A, and B1, C2 as cue / no cue. For each label it prints the seeds' values, their mean and a 95% confidence interval
over seeds (Student's t, n - 1 degrees of freedom), and the trial-to-trial spread within a seed (the standard error
of dB1 and dC2 from the trials). compare="A vs B" prints the same for the per-seed difference between two labels.
"""
import sys

import numpy as np
from scipy import stats

from step9b_figures import runs

KEYS = ["dA+", "dA-", "drest", "dB1", "dC2"]
RATIOS = ["completion", "B1", "C2"]


def per_trial(r, cued):
    """Per-trial values for the trials with this cue: rates during the cue and answers to pulses 1 and 2."""
    c = r.seq["cue_ms"] / 1000
    s = r.seq
    offs = [o / 1000 for o in s["pulse_offsets_ms"]]
    w = (s["pulse_ms"] + 30) / 1000
    out = []
    for t in r.ats(cued):
        row = {g: r.count(g, t, t + c) / c for g in ("A+", "A-", "rest") if g in r.groups}
        row["B1"] = r.count("B", t + offs[0], t + offs[0] + w)
        row["C2"] = r.count("C", t + offs[1], t + offs[1] + w)
        out.append(row)
    return out


def measures(r):
    a, n = per_trial(r, "A"), per_trial(r, None)
    mean = lambda rows, k: np.mean([x[k] for x in rows])
    m = {}
    for k in ("A+", "A-", "rest"):
        if k in a[0]:
            m["d" + k] = mean(a, k) - mean(n, k)
    for k in ("B1", "C2"):
        m["d" + k] = mean(a, k) - mean(n, k)
        # standard error of the difference from the trials
        m["se" + k] = np.sqrt(np.var([x[k] for x in a], ddof=1) / len(a) + np.var([x[k] for x in n], ddof=1) / len(n))
        m[k] = mean(a, k) / mean(n, k) if mean(n, k) > 0 else np.inf
        m[k + "a"], m[k + "n"] = mean(a, k), mean(n, k)
    if "A-" in a[0]:
        m["completion"] = (mean(a, "A-") - mean(a, "rest")) / (mean(a, "A+") - mean(a, "rest"))
    m["trials"] = (len(a), len(n))
    return m


def ci(vals):
    v = np.asarray(vals, float)
    v = v[np.isfinite(v)]
    if len(v) < 2:
        return np.mean(v) if len(v) else np.nan, np.nan, np.nan
    h = stats.t.ppf(0.975, len(v) - 1) * np.std(v, ddof=1) / np.sqrt(len(v))
    return np.mean(v), np.mean(v) - h, np.mean(v) + h


def fmt(vals, digits=2):
    m, lo, hi = ci(vals)
    each = " ".join(f"{x:.{digits}f}" for x in vals)
    return f"{m:.{digits}f} [{lo:.{digits}f}, {hi:.{digits}f}]  ({each})"


def report(label, ms, keys):
    print(f"\n{label}: {len(ms)} seeds, {ms[0]['trials'][0]} cue and {ms[0]['trials'][1]} no-cue trials each")
    for k in keys:
        if all(k in m for m in ms):
            print(f"  {k:10s} {fmt([m[k] for m in ms])}")
    for k in ("B1", "C2"):
        print(f"  {k} cue, none: " + ", ".join(f"{m[k + 'a']:.2f} / {m[k + 'n']:.2f}" for m in ms)
              + f"; trial SE of d{k}: " + " ".join(f"{m['se' + k]:.2f}" for m in ms))


def main():
    args = sys.argv[1:]
    opts = dict(a.split("=", 1) for a in args[1:])
    per = {}
    for label, r in runs(args[0]):
        per.setdefault(label, []).append(measures(r))
    for label, ms in per.items():
        report(label, ms, KEYS + RATIOS)
    for pair in filter(None, opts.get("compare", "").split(",")):
        a, b = pair.split(" vs ", 1)
        diffs = [{k: x[k] - y[k] for k in KEYS if k in x and k in y} | {"trials": x["trials"]}
                 for x, y in zip(per[a], per[b])]
        print(f"\n{a} minus {b}, paired by seed:")
        for k in KEYS:
            if all(k in d for d in diffs):
                print(f"  {k:10s} {fmt([d[k] for d in diffs])}")
    if "csv" in opts:
        with open(opts["csv"], "w") as f:
            f.write("label,seed_index," + ",".join(KEYS + RATIOS) + "\n")
            for label, ms in per.items():
                for i, m in enumerate(ms):
                    f.write(f"{label},{i}," + ",".join(f"{m.get(k, np.nan):.4f}" for k in KEYS + RATIOS) + "\n")


if __name__ == "__main__":
    main()
