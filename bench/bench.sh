#!/bin/bash
# usage: bench/bench.sh INTERPRETER [REFERENCE]
#
# Runs each program here three times with INTERPRETER and prints the shortest
# wall-clock time, in seconds. Given a REFERENCE such as python3, it also says
# whether the two print the same output.
set -u
if [ $# -lt 1 ]; then awk 'NR > 1 && /^#/ { sub(/^# ?/, ""); print; next } NR > 1 { exit }' "$0"; exit 2; fi
absolute() { case $1 in */*) echo "$(cd "$(dirname "$1")" && pwd)/$(basename "$1")";; *) echo "$1";; esac; }
interp=$(absolute "$1") ref=$(absolute "${2:-}")
cd "$(dirname "$0")"
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
TIMEFORMAT=%R
for f in hello fib loops mandelbrot nqueens objects sorting strings dicts; do
  best=
  for _ in 1 2 3; do
    t=$( { time "$interp" $f.py > "$tmp/out" 2>&1; } 2>&1 )
    if [ -z "$best" ] || awk "BEGIN { exit !($t < $best) }"; then best=$t; fi
  done
  same=
  if [ -n "$ref" ]; then
    "$ref" $f.py > "$tmp/ref" 2>&1
    if cmp -s "$tmp/out" "$tmp/ref"; then same=same; else same=DIFFERENT; fi
  fi
  printf '%-11s %7s %s\n' $f "$best" "$same"
done
