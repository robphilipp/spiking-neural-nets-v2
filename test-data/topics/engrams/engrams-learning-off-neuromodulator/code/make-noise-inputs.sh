#!/usr/bin/env bash
# Makes copies of a project's learn-and-recall-noisy.inputs.toml with a different noise rate (Hz per pixel), named
# noise-<hz>hz.inputs.toml, in OUT_DIR. Used for the 10 and 20 Hz runs in docs/notes.md (not project input files).
#
#   ./make-noise-inputs.sh PROJECT_DIR OUT_DIR HZ [HZ ...]
#   e.g. ./make-noise-inputs.sh .. /tmp/engram-noise 10 20
set -euo pipefail
[ $# -ge 3 ] || { sed -n 2,6p "$0"; exit 1; }
src="$1/learn-and-recall-noisy.inputs.toml"; out="$2"; shift 2
mkdir -p "$out"
for hz in "$@"; do
  sed "s/^hz = 5$/hz = $hz/" "$src" > "$out/noise-${hz}hz.inputs.toml"
  grep -q "^hz = $hz$" "$out/noise-${hz}hz.inputs.toml" || { echo "no 'hz = 5' line in $src" >&2; exit 1; }
done
