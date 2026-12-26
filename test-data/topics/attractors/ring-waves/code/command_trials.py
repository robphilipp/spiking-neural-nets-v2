"""Tests the phase-independent commands: many commands, each at a random moment of the wave.

  python3 code/command_trials.py write OUT.inputs.toml [--steps 30] [--seed 1]
  python3 code/command_trials.py check OUT.inputs.toml RUN_DIR [RUN_DIR ...]

`write` makes an input file of independent trials, STEP_MS each: a switch to the starting pattern (a stop and its
launches), then, 700 ms in, a command at a random point of the wave's turn (uniform over one turn), so together the
trials sample every phase. The commands cycle through add (cw -> cw2), remove (cw2 -> cw), reverse (cw -> ccw), add
(ccw -> ccw2), remove (ccw2 -> ccw), reverse (ccw -> cw), and remove (cw -> quiet). The plan is saved next to the
input file (.json).

`check` decodes each run with code/waves.py and, for each command, compares the pattern from 300 ms after it to the
next command with the one expected; it prints a table per command and the commands that failed, with their phase.
A command counts only if the pattern before it was the one expected (otherwise its trial is "skipped").
"""
import json
import os
import random
import sys
from collections import Counter

sys.path.insert(0, os.path.dirname(__file__))
import make_network as mn  # noqa: E402

STEP_MS = 1500
FIRST_MS = 500
COMMAND_AT_MS = 700
CYCLE = [("add", "cw1", "cw2"), ("remove", "cw2", "cw1"), ("reverse", "cw1", "ccw1"),
         ("add", "ccw1", "ccw2"), ("remove", "ccw2", "ccw1"), ("reverse", "ccw1", "cw1"), ("remove", "cw1", "-")]
START = {"cw1": "cw", "ccw1": "ccw", "cw2": "cw2", "ccw2": "ccw2"}


def write(out, steps, seed):
    rng = random.Random(seed)
    turn = mn.N * mn.HOP_MS
    plan, sources = [], []
    for i in range(steps):
        cmd, before, after = CYCLE[i % len(CYCLE)]
        t0 = FIRST_MS + i * STEP_MS
        t = t0 + COMMAND_AT_MS + round(rng.uniform(0, turn))
        plan.append({"t": t, "end": t0 + STEP_MS, "command": cmd, "before": before, "after": after})
        sources.append(("\n" if sources else "") + mn.switch(START[before], t0))
        sources.append("\n" + mn.command(cmd, t))
    end = FIRST_MS + steps * STEP_MS + 500
    sources.append("\n" + mn.stop(end - 400))
    doc = f"""
# Commands from any phase

{steps} independent trials, {STEP_MS} ms each: a switch to the starting pattern, then a command at a random point of the
wave's turn, cycling through add, remove and reverse in both directions, and remove on one wave (plan seed {seed}). Written by `code/command_trials.py`, which also checks a
run against the plan.
"""
    old = mn.OUT
    mn.OUT = os.path.dirname(os.path.abspath(out))
    try:
        mn.write(os.path.basename(out).replace(".inputs.toml", ""), doc, *sources)
    finally:
        mn.OUT = old
    with open(out.replace(".inputs.toml", ".json"), "w") as f:
        json.dump({"steps": steps, "seed": seed, "end_ms": end, "plan": plan}, f, indent=1)


def pattern_between(rows, lo, hi):
    """The most common pattern among the 250 ms bins inside [lo, hi), and its share of them."""
    pats = [p for (t, *_, p) in rows if t >= lo and t + 250 <= hi]
    if not pats:
        return "?", 0.0
    top, n = Counter(pats).most_common(1)[0]
    return top, n / len(pats)


def check(plan_file, runs):
    from waves import decode, volleys
    plan = json.load(open(plan_file.replace(".inputs.toml", ".json")))["plan"]
    tally, fails = {}, []
    for run in runs:
        rows, vs = decode(run, 250)
        for i, step in enumerate(plan):
            t = step["t"]
            before, _ = pattern_between(rows, t - 500, t)
            after, share = pattern_between(rows, t + 300, step["end"])
            key = (step["command"], step["before"], step["after"])
            k = tally.setdefault(key, Counter())
            if before != step["before"]:
                k["skipped"] += 1
                continue
            ok = after == step["after"] and share >= 0.99
            k["ok" if ok else "failed"] += 1
            if not ok:
                # where the wave was: the last volley before the command
                last = [(tv, g) for tv, g in vs if tv <= t]
                where = f"g{last[-1][1]} {t - last[-1][0]:.0f} ms before" if last else "-"
                fails.append((os.path.basename(run), t, step["command"], step["before"], after, where))
    print("command  from   to     ok  failed  skipped")
    total = Counter()
    for (cmd, b, a), k in tally.items():
        total.update(k)
        print(f"{cmd:8s} {b:6s} {a:6s} {k['ok']:3d} {k['failed']:6d} {k['skipped']:8d}")
    print(f"all                    {total['ok']:3d} {total['failed']:6d} {total['skipped']:8d}")
    for f in fails:
        print("failed:", *f)


if __name__ == "__main__":
    args = sys.argv[1:]
    opt = lambda name, default: int(args[args.index(name) + 1]) if name in args else default
    if args[0] == "write":
        write(args[1], opt("--steps", 30), opt("--seed", 1))
    else:
        check(args[1], [a for a in args[2:] if not a.startswith("--")])
