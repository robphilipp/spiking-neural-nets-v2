#!/usr/bin/env bash
# Writes the input files of engram-ei and of the projects split from it, each with its settings (make_inputs.py says
# what they mean). engram-core's core-*.inputs.toml aren't written here.
set -euo pipefail
cd "$(dirname "$0")/.."
py="${PYTHON:-python3}"

ONLY=baseline,encode-and-recall,control,three-assemblies,link,continual,pools "$py" code/make_inputs.py
# Elements back to back.
ONLY=seq "$py" code/make_inputs.py
# Elements 130 ms apart, a 30 ms cue, and weak pulses every 100 ms from 100 ms after it. inh, not inh-: the inhibitory
# engrams' cells (inhA to inhC) get the background too.
clocked="SEQ_GAP_MS=100 SEQ_CUE_MS=30 SEQ_PULSE_OFFSET_MS=100 SEQ_PULSE_HZ=120 INH_PREFIX=inh ONLY=seq-replay"
env $clocked OUT=../engram-sequences "$py" code/make_inputs.py
env $clocked SEQ_SIZE=120 OUT=../engram-sequences-large "$py" code/make_inputs.py
# Drives every control neuron: the holder through the trials, the freezer except 1 s from each cue, and between trials
# the forgetter, with a pulse to every inh cell.
ONLY=wm WM_HOLD=1 WM_FREEZE_OPEN_MS=1000 WM_FORGET_MS=200 WM_CLEAR_MS=200 "$py" code/make_inputs.py
