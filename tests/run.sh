#!/bin/bash
# Compiles the tests and compares what they print with CPython, which has to be python3.
#
# usage: tests/run.sh COMPILER [TEST.py...]
#
# Uses rustc in place of Rattle to be quick, so it proves nothing. COMPILER is the compiler, built with
# Rattle or rustc. JOBS sets how many tests run at a time.
set -u
if [ $# -lt 1 ]; then awk 'NR > 1 && /^#/ { sub(/^# ?/, ""); print; next } NR > 1 { exit }' "$0"; exit 2; fi
compiler=$(cd "$(dirname "$1")" && pwd)/$(basename "$1"); shift
root=$(cd "$(dirname "$0")/.." && pwd)
[ $# -gt 0 ] || set -- "$root"/tests/language/*.py "$root"/tests/library/*.py "$root"/tests/stops/*.py
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
export compiler root work
rustc --edition 2024 -O --crate-type rlib --crate-name rt -o "$work/librt.rlib" "$root/runtime/src/lib.rs" 2> "$work/rt.err" ||
  { grep -E '^error' -A 6 "$work/rt.err" | head -40; exit 1; }
rustc --edition 2024 -O --crate-type rlib --crate-name script --extern "rt=$work/librt.rlib" -o "$work/libscript.rlib" "$root/script/src/lib.rs" 2> "$work/rt.err" ||
  { grep -E '^error' -A 6 "$work/rt.err" | head -40; exit 1; }

# Adds the exit code to the output, and the last line of the message if the program failed.
ended() { local code=$?; echo "exit $code" >> "$1"; [ $code = 0 ] || tail -1 "$1.err" >> "$1"; }
check() {
  local test=$1 dir; dir=$work/$(basename "$(dirname "$test")")_$(basename "$test" .py)
  local name; name=$(basename "$(dirname "$test")")/$(basename "$test" .py)
  mkdir -p "$dir"
  local input=/dev/null; [ ! -e "${test%.py}.input" ] || input=${test%.py}.input
  # A test names the options that it needs in its first line.
  local options; options=$(sed -n '1s/^# flags: //p' "$test")
  if ! "$compiler" --lib "$root/lib" $options "$test" > "$dir/main.rs" 2> "$dir/err"; then
    echo "FAIL $name: $(tail -1 "$dir/err")"; return
  fi
  if ! rustc --edition 2024 -C opt-level=0 "$dir/main.rs" --extern "rt=$work/librt.rlib" --extern "script=$work/libscript.rlib" -o "$dir/run" 2> "$dir/err"; then
    echo "FAIL $name: rustc refuses the code"; grep -E '^error' -A 6 "$dir/err" | head -24; return
  fi
  "$dir/run" < "$input" > "$dir/out" 2> "$dir/out.err"; ended "$dir/out"
  # A test in stops/ does what a compiled program can't: it has to stop there with this message.
  local stops; stops=$(sed -n '1s/^# stops: //p' "$test")
  if [ -n "$stops" ]; then
    if grep -q '^exit 1$' "$dir/out" && grep -qF -- "$stops" "$dir/out.err"; then echo "PASS $name"; else echo "FAIL $name"; cat "$dir/out" "$dir/out.err"; fi
    return
  fi
  python3 "$test" < "$input" > "$dir/want" 2> "$dir/want.err"; ended "$dir/want"
  if cmp -s "$dir/out" "$dir/want"; then echo "PASS $name"; else echo "FAIL $name"; diff "$dir/out" "$dir/want" | head -20; fi
}
export -f check ended
printf '%s\n' "$@" | xargs -P "${JOBS:-6}" -I{} bash -c 'check "$1"' _ {} | tee "$work/results"
echo "$(grep -c '^PASS' "$work/results")/$# passed"
! grep -q '^FAIL' "$work/results"
