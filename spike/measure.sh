#!/bin/sh
# Mac and Linux: measures the release build five times with the graphics card and five times without.
# Usage: ./measure.sh [runs]. Results go to results/<system>.jsonl
cd "$(dirname "$0")" || exit 1
app=target/release/rustblock-spike
runs=${1:-5}
mkdir -p results
out="results/$(uname -s)-$(uname -m).jsonl"
: > "$out"
now() { perl -MTime::HiRes=time -e 'printf "%.3f", time * 1000'; }
for force in 0 1; do
  i=0
  while [ "$i" -lt "$runs" ]; do
    i=$((i + 1))
    SPIKE_START_MS=$(now) FLOEM_FORCE_TINY_SKIA=$force "$app" --bench >> "$out" || echo "run $i failed" >&2
  done
done
cat "$out"
