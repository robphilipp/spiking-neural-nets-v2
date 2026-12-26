#!/usr/bin/env bash
# Runs the measurement (measure.spec.ts) for one network over some input files.
#
#   ./run-measure.sh NETWORK.boo OUT.json INPUT.inputs.toml [INPUT.inputs.toml ...]
#
# Optional environment: SEEDS (default 1,2,3,4), SLOTS (presentations; default the whole run), DESIGN (design.json
# of a project written with PROJECT_OUT; default the one beside this script), FEATURES=1 (also
# record every feature neuron's spikes). Needs the UI built once (`npm run build` in apps/spikes-ui) and the repo's
# npm dependencies. Input files must sit in the project folder (their data tables are read relative to them).
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/../../../../.." && pwd)"
abs() { echo "$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"; }
[ $# -ge 3 ] || { sed -n 2,10p "$0"; exit 1; }
net="$(abs "$1")"; out="$(abs "$2")"; shift 2
files=""; for f in "$@"; do files="${files:+$files,}$(abs "$f")"; done
spec="$repo/apps/spikes-ui/e2e/zz-engram-assemblies-measure.spec.ts"
cp "$here/measure.spec.ts" "$spec"
trap 'rm -f "$spec"' EXIT
cd "$repo/apps/spikes-ui"
export FILES="$files" DESIGN="${DESIGN:-$here/design.json}" OUT="$out" SEEDS="${SEEDS:-1,2,3,4}" NET="$net" FEATURES="${FEATURES:-0}" PIXELS="${PIXELS:-0}" EXTRA="${EXTRA:-}"
npx playwright test "e2e/$(basename "$spec")" --reporter=line
