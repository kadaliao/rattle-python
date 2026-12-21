#!/bin/bash
# usage: bench/compiled.sh FOLDER [REFERENCE]
#
# Times the programs in bench/compiled/ as scripts/compile.sh compiled them into
# FOLDER, beside REFERENCE, which is python3 unless you name another. Prints the
# shortest of five wall-clock times of each executable and of three of
# REFERENCE, in seconds, and whether the two print the same output.
set -u
if [ $# -lt 1 ]; then awk 'NR > 1 && /^#/ { sub(/^# ?/, ""); print; next } NR > 1 { exit }' "$0"; exit 2; fi
folder=$(cd "$1" && pwd) ref=${2:-python3}
cd "$(dirname "$0")/compiled" || exit 1
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
TIMEFORMAT=%R
# best RUNS OUTPUT COMMAND...
best() {
  local runs=$1 out=$2 least= t; shift 2
  while [ "$runs" -gt 0 ]; do
    t=$( { time "$@" > "$out" 2>&1; } 2>&1 )
    if [ -z "$least" ] || awk "BEGIN { exit !($t < $least) }"; then least=$t; fi
    runs=$((runs - 1))
  done
  echo "$least"
}
printf '%-14s %9s %9s %7s\n' program compiled reference faster
for f in *.py; do
  name=${f%.py}
  [ -x "$folder/$name" ] || { echo "$name isn't in $folder"; continue; }
  a=$(best 5 "$tmp/out" "$folder/$name") b=$(best 3 "$tmp/ref" "$ref" "$f")
  if cmp -s "$tmp/out" "$tmp/ref"; then same=same; else same=DIFFERENT; fi
  awk "BEGIN { printf \"%-14s %9.3f %9.3f %6.0fx %s\n\", \"$name\", $a, $b, $b / ($a > 0 ? $a : 0.001), \"$same\" }"
done
