#!/usr/bin/env bash
# Runs the project from the command line, records it, and prints the statistics for its protocol.
#
#   code/run.sh INPUTS.inputs.toml RECORD_DIR [SEED]
#
# NET picks another network (default network.boo), e.g. NET=variants/step6-excitability.boo for the link protocols.
# baseline.inputs.toml runs 30 s and prints rates, CV and synchrony (baseline_stats.py). encode-and-recall and
# control run 50 s and print the weights by class (assembly_stats.py) and the responses to the cues
# (recall_stats.py). three-assemblies runs 95 s and prints the weights by class and the cross-talk between
# assemblies (crosstalk_stats.py). link-short and link-long run 57 s and 115 s and print the allocation and linking
# statistics (link_stats.py). Needs the release build (`cargo build --release`) and Python with pyarrow, numpy and scipy
# (set PYTHON to use another interpreter). Weight recordings are large (about 1 GB for 50 s); KEEP_WEIGHTS=1 keeps them.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"; project="$(dirname "$here")"; repo="$(cd "$project/../../.." && pwd)"
inputs="$1"; rec="$2"; seed="${3:-1}"; py="${PYTHON:-python3}"
case "$(basename "$inputs")" in
    baseline*) dur=30s ;; three-assemblies*) dur=95s ;; link-short*) dur=57s ;; link-long*) dur=115s ;; *) dur=50s ;;
esac
net="$project/${NET:-network.boo}"
rm -rf "$rec"
"$repo/target/release/spikes" run "$net" --inputs "$inputs" --for "$dur" --seed "$seed" --shards 4 --record "$rec" -q
cd "$here"
if [[ "$(basename "$inputs")" == baseline* ]]; then
    "$py" baseline_stats.py "$rec"
elif [[ "$(basename "$inputs")" == link-* ]]; then
    label="$(basename "$inputs" .inputs.toml)"; "$py" link_stats.py "$rec" "${label#link-}"
    [ "${KEEP_WEIGHTS:-0}" = 1 ] || rm -f "$rec/weights.arrows"
elif [[ "$(basename "$inputs")" == three-assemblies* ]]; then
    "$py" assembly_stats.py "$rec" --assembly A=0-79 B=80-159 C=140-219 --times 0,20,40,60,95 \
        --windows encode-A:18-19 encode-B:38-39 encode-C:58-59 idle:60-65
    "$py" crosstalk_stats.py "$rec" --assembly A=0-79 B=80-159 C=140-219 --block A-50:0-39:65-70 B-50:80-119:70-75 \
        C-50:180-219:75-80 A-25:0-19:80-85 B-25:80-99:85-90 C-25:200-219:90-95
    [ "${KEEP_WEIGHTS:-0}" = 1 ] || rm -f "$rec/weights.arrows"
else
    "$py" assembly_stats.py "$rec" --times 0,20,50 --windows encode-on:18-19 idle:21-25 recall:25-50
    "$py" recall_stats.py "$rec" --block 10%:8:25-30 20%:16:30-35 40%:32:35-40 60%:48:40-45 80%:64:45-50
    [ "${KEEP_WEIGHTS:-0}" = 1 ] || rm -f "$rec/weights.arrows"
fi
