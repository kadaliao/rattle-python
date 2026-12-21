#!/bin/bash
# usage: tests/run.sh /path/to/interpreter-binary
BIN="$1"
if [ -z "$BIN" ]; then
  echo "usage: $0 /path/to/interpreter-binary" >&2
  exit 2
fi
DIR="$(cd "$(dirname "$0")" && pwd)"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
pass=0
total=0
for f in "$DIR"/*.py; do
  [ -e "$f" ] || continue
  total=$((total + 1))
  name="$(basename "$f")"
  expected="${f%.py}.expected"
  perl -e 'alarm 10; exec @ARGV' -- "$BIN" "$f" > "$TMP/out" 2> "$TMP/err"
  rc=$?
  if [ -f "$expected" ] && diff "$expected" "$TMP/out" > "$TMP/diff" 2>&1; then
    pass=$((pass + 1))
    if [ $rc -ne 0 ]; then
      echo "PASS $name (warning: exit code $rc)"
    else
      echo "PASS $name"
    fi
  else
    echo "FAIL $name (exit code $rc)"
    if [ -f "$expected" ]; then
      head -n 10 "$TMP/diff" | sed 's/^/    /'
    else
      echo "    missing $expected"
    fi
    if [ -s "$TMP/err" ]; then
      echo "    stderr:"
      head -n 5 "$TMP/err" | sed 's/^/      /'
    fi
  fi
done
echo "$pass/$total passed"
[ "$pass" -eq "$total" ]
