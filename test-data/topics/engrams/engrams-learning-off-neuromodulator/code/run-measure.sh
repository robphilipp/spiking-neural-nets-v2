#!/usr/bin/env bash
# Runs the long measurement (measure-long.spec.ts) for one network over some input files.
#
#   ./run-measure.sh NETWORK.boo OUT.json INPUT.inputs.toml [INPUT.inputs.toml ...]
#
# Optional environment: SEEDS (default 1,2,3,4), SLOTS (default 333 presentations = 200 s).
# Needs the UI built once (`npm run build` in apps/spikes-ui) and npm dependencies installed at the repo root.
# Example (the three project files, as in docs/notes.md):
#   ./run-measure.sh ../network.boo data/learning-off.json ../learn-and-recall.inputs.toml \
#       ../learn-and-recall-some-noise.inputs.toml ../learn-and-recall-noisy.inputs.toml
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/../../../../.." && pwd)"
abs() { echo "$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"; }
[ $# -ge 3 ] || { sed -n 2,10p "$0"; exit 1; }
net="$(abs "$1")"; out="$(abs "$2")"; shift 2
files=""; for f in "$@"; do files="${files:+$files,}$(abs "$f")"; done
spec="$repo/apps/spikes-ui/e2e/zz-engram-measure-long.spec.ts"
cp "$here/measure-long.spec.ts" "$spec"
trap 'rm -f "$spec"' EXIT
cd "$repo/apps/spikes-ui"
FILES="$files" GLYPHS="$here/glyphs.json" OUT="$out" SEEDS="${SEEDS:-1,2,3,4}" SLOTS="${SLOTS:-333}" NET="$net" \
  npx playwright test "e2e/$(basename "$spec")" --reporter=line
