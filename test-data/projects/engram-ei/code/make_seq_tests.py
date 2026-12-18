"""Test-only sequence protocols, for a network whose learned weights are loaded from a training run (step 9).

    python make_seq_tests.py OUT_PREFIX

writes OUT_PREFIX.inputs.toml and OUT_PREFIX.json. Train first with the usual protocol and save the weights
(`spikes run NET --inputs seq-replay.inputs.toml --for 245s --seed S --save-weights W`), then test any variant with
the same neurons and connections: `spikes run VARIANT --inputs OUT_PREFIX.inputs.toml --load-weights W --seed S`.
The run starts at rest, with learning off throughout (the gate fires the whole time).

Each test, every SEQ_TEST_EVERY_MS from 2 s: a cue to A, B or C (or none), then pulses, as in seq-replay. The
make_inputs.py settings apply (SEQ_CUE_MS, SEQ_CUE_FRACTION, SEQ_PULSES, SEQ_PULSE_*). And:

    SEQ_PAUSE_AFTER=k SEQ_PAUSE_MS=d   after the k-th pulse, the next ones come d ms later (an interrupted sequence)
    SEQ_KINDS=A,B,C,-                  which tests ("-": no cue), each SEQ_TESTS times, in turn
    SEQ_PULSES=0                       no pulses: the cue alone (fast replay, step9-slow.boo)
    SEQ_WM=1                           for networks with step 8's fast layer (step9-wm.boo): the "freezer" neuron
                                       fires except from each cue to the end of its pulses, so the fast layer learns
                                       only then, and the "forgetter" fires for 200 ms, 600 ms before the next test
"""
import json
import os
import sys

import make_inputs as mi

PAUSE_AFTER = int(os.environ.get("SEQ_PAUSE_AFTER", 0))
PAUSE_MS = int(os.environ.get("SEQ_PAUSE_MS", 0))
WM = os.environ.get("SEQ_WM", "") == "1"
KINDS = [None if k == "-" else k for k in os.environ.get("SEQ_KINDS", "A,B,C,-").split(",")]
START_MS = 2000


def main():
    out = sys.argv[1]
    every = mi.SEQ_TEST_EVERY_MS
    tests = [(KINDS[k % len(KINDS)], START_MS + k * every) for k in range(mi.SEQ_TESTS * len(KINDS))]
    end_ms = START_MS + len(tests) * every
    first = mi.SEQ_PULSE_OFFSET_MS or mi.SEQ_CUE_MS + mi.SEQ_PULSE_EVERY_MS
    offsets = [first + k * mi.SEQ_PULSE_EVERY_MS + (PAUSE_MS if PAUSE_AFTER and k >= PAUSE_AFTER else 0)
               for k in range(mi.SEQ_PULSES)]
    p = mi.SEQ_PULSE
    parts = [mi.doc("Sequences: tests only", [
        f"Tests only, for a network with learned weights loaded (`--load-weights`): every {every // 1000} s from "
        f"{START_MS // 1000} s, a {mi.SEQ_CUE_MS} ms cue to "
        + ("part of " if mi.SEQ_CUE_FRACTION < 1 else "") + "A, B or C, or none, then "
        f"{mi.SEQ_PULSES} pulses to every exc cell at {', '.join(str(o) for o in offsets)} ms from the cue's start. "
        "Learning off. Written by `code/make_seq_tests.py`.",
    ]), '\ndescription = "Sequences: tests only (cue, then pulses), for loaded weights."\n', mi.background()]
    for name, cells in mi.SEQ.items():
        part = cells[:round(len(cells) * mi.SEQ_CUE_FRACTION)]
        at = [t for n, t in tests if n == name]
        if not at:
            continue   # never cued (SEQ_KINDS)
        parts.append(f'''
[[source]]
name = "cue-{name}"
kind = "signal"
neurons = {{ regex = "{mi.regex(part)}" }}
duration = "{end_ms / 1000:.0f} s"
formula = "{" + ".join(mi.window(t, t + mi.SEQ_CUE_MS) for t in at)}"
sample = "1 ms"
encoding = {{ kind = "rate", max_hz = {mi.SEQ_DRIVE["max_hz"]}, mv = {mi.SEQ_DRIVE["mv"]} }}
''')
    pulses = [t + o for _, t in tests for o in offsets]
    last = (offsets[-1] + p["ms"]) if offsets else mi.SEQ_CUE_MS
    if pulses:
        parts.append(f'''
[[source]]
name = "pulses"
kind = "signal"
neurons = {{ prefix = "exc-" }}
duration = "{end_ms / 1000:.0f} s"
formula = "{" + ".join(mi.window(t, t + p["ms"]) for t in pulses)}"
sample = "1 ms"
encoding = {{ kind = "rate", max_hz = {p["max_hz"]}, mv = {p["mv"]} }}
''')
    if WM:
        parts.append(f'''
# Freeze: the freezer neuron fires except from each cue to the end of its pulses, so the fast layer learns only then.
[[source]]
name = "freezer"
kind = "signal"
neurons = {{ prefix = "freezer" }}
duration = "{end_ms / 1000:.0f} s"
formula = "1 - ({" + ".join(mi.window(t, t + last) for _, t in tests)})"
sample = "1 ms"
encoding = {{ kind = "rate", max_hz = 100, mv = 10 }}

# Forget: the forgetter neuron fires for 200 ms, 600 ms before each next test, wiping the fast layer.
[[source]]
name = "forgetter"
kind = "signal"
neurons = {{ prefix = "forgetter" }}
duration = "{end_ms / 1000:.0f} s"
formula = "{" + ".join(mi.window(t + every - 600, t + every - 400) for _, t in tests)}"
sample = "1 ms"
encoding = {{ kind = "rate", max_hz = 100, mv = 10 }}
''')
    parts.append(mi.gate("1", end_ms // 1000, "Learning off throughout: the gate fires at about 100 Hz the whole time."))
    with open(out + ".inputs.toml", "w") as f:
        f.write("".join(parts))
    with open(out + ".json", "w") as f:
        json.dump({"assemblies": {n: [c.start, c.stop - 1] for n, c in mi.SEQ.items()}, "cue_ms": mi.SEQ_CUE_MS,
                   "pulses": mi.SEQ_PULSES, "pulse_every_ms": mi.SEQ_PULSE_EVERY_MS, "pulse_ms": p["ms"],
                   "first_pulse_ms": first, "pulse_offsets_ms": offsets,
                   **({"cue_fraction": mi.SEQ_CUE_FRACTION} if mi.SEQ_CUE_FRACTION < 1 else {}),
                   "order": list(mi.SEQ), "end_ms": end_ms,
                   "tests": [{"block": "after", "cued": n, "at": t} for n, t in tests]}, f, indent=1)
    print(f"wrote {out}.inputs.toml ({end_ms / 1000:g} s) and {out}.json")


if __name__ == "__main__":
    main()
