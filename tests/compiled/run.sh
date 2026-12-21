#!/bin/bash
# Compares compiled programs with CPython, with rustc in place of Rattle to be quick.
#
# usage: tests/compiled/run.sh RATTLE_PYTHON [TEST.py...]
set -u
bin=$1; shift
here=$(cd "$(dirname "$0")" && pwd); root=$here/../..
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
[ $# -gt 0 ] || set -- "$here"/[0-9]*.py "$here"/errors/*.py "$here"/stops/*.py
export bin root work

check() {
  local test=$1 name; name=$(basename "$test" .py)
  local dir=$work/$name; mkdir -p "$dir"; cp "$root/runtime/rt.rs" "$dir/"
  local input=/dev/null; [ ! -e "${test%.py}.input" ] || input=${test%.py}.input
  if ! "$bin" --emit "$test" > "$dir/main.rs" 2> "$dir/err"; then
    # A test in errors/ names the message that it expects in its first line.
    local want; want=$(sed -n '1s/^# error: //p' "$test")
    if [ -n "$want" ] && grep -qF -- "$want" "$dir/err"; then echo "PASS $name"; return; fi
    echo "FAIL $name: $(cat "$dir/err")"; return
  fi
  if grep -q '^# error: ' "$test"; then echo "FAIL $name: it compiles, but should not"; return; fi
  if ! rustc --edition 2021 -O -C overflow-checks=on "$dir/main.rs" -o "$dir/run" 2> "$dir/err"; then
    echo "FAIL $name: rustc refuses the code"; grep -E '^error' -A 6 "$dir/err" | head -24; return
  fi
  "$dir/run" < "$input" > "$dir/out" 2> "$dir/out.err"; echo "exit $?" >> "$dir/out"; tail -1 "$dir/out.err" >> "$dir/out"
  # A test in stops/ does what a compiled program can't: it has to stop there with this message.
  local stops; stops=$(sed -n '1s/^# stops: //p' "$test")
  if [ -n "$stops" ]; then
    if grep -q '^exit 1$' "$dir/out" && grep -qF -- "$stops" "$dir/out.err"; then echo "PASS $name"; else echo "FAIL $name"; cat "$dir/out" "$dir/out.err"; fi
    return
  fi
  python3 "$test" < "$input" > "$dir/want" 2> "$dir/want.err"; echo "exit $?" >> "$dir/want"; tail -1 "$dir/want.err" >> "$dir/want"
  if cmp -s "$dir/out" "$dir/want"; then echo "PASS $name"; else echo "FAIL $name"; diff "$dir/out" "$dir/want" | head -20; fi
}
export -f check
printf '%s\n' "$@" | xargs -P 6 -I{} bash -c 'check "$1"' _ {} | tee "$work/results"
echo "$(grep -c '^PASS' "$work/results")/$# passed"
! grep -q '^FAIL' "$work/results"
