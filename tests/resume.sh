#!/bin/bash
# Checks that scripts/prove.sh goes on where it stopped only if nothing changed that its results depend on.
#
# usage: tests/resume.sh
#
# Takes a few seconds on Linux, and proves nothing: a small script stands in for Rattle's compiler. The
# "executable" that it leaves is a hash that depends on the sources, so an old one would show.
set -u
here=$(cd "$(dirname "$0")/.." && pwd)
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
repo=$work/repo R=$work/rattle calls=$work/calls failed=0
export calls

# A repository with one small source for each crate, and a Rattle checkout with one for each library
mkdir -p "$repo"/{src,runtime/src,script/src,scripts,lib,demo} "$R"/{bazel,build/compiler/proving/logic-hashes/src}
cp "$here"/scripts/{prove,compile}.sh "$repo/scripts/"
echo 'fn main() {}' > "$repo/src/main.rs"; echo 'pub fn a() {}' > "$repo/runtime/src/lib.rs"
echo 'pub fn b() {}' > "$repo/script/src/lib.rs"; ln -s ../../src/main.rs "$repo/script/src/shared.rs"
for c in core os access global alloc heap std; do mkdir -p "$R/library/$c/src"; echo "// $c" > "$R/library/$c/src/lib.rt"; done
for l in antt/lib/native-text logic/checker logic/linux/descriptors logic/linux/host logic/reordering; do
  mkdir -p "$R/$l/src"; echo "-- $l" > "$R/$l/src/A.antt"; done
touch "$R/bazel/BUILD.bazel" "$R/build/compiler/proving/logic-hashes/src/lib.rt"
echo 'echo "$1 $(cat "$2"/*.antt | sha256sum)"' > "$R/bazel/hash_library.sh"
cat > "$R/build/rattle" <<'S'
#!/bin/bash
# In place of Rattle's compiler: writes the outputs that a step should, each a hash of the files that the step is given
step=$1; echo "$*" >> "$calls"
[ "$step" != "${FAIL_AT:-}" ] || { echo "stopped at $step"; exit 1; }
while [ $# -gt 0 ]; do
  case $1 in --output | --codegen-output | --export-output)
    if [ "$step" = logic ]; then echo ok > "$2/checked"; else
      { echo "$step"; for a; do [ ! -f "$a" ] || cat "$a"; done; } | sha256sum > "$2"; fi ;;
  esac
  shift
done
S
chmod +x "$R/build/rattle"

prove() { : > "$calls"; "$repo/scripts/prove.sh" "$R" "$@" > "$work/log" 2>&1; }
pass() { echo "PASS $1"; }
fail() { echo "FAIL $1"; tail -15 "$work/log"; failed=1; }
state() { (cd "$1" && find . -type f ! -path './programs/*' -exec sha256sum {} + | sort -k2); }
# goes_on NAME ARGUMENT...: the script has to succeed without calling the compiler
goes_on() { local n=$1; shift; if prove "$@" && [ ! -s "$calls" ]; then pass "$n"; else fail "$n"; fi; }
# refuses NAME ARGUMENT...: the script has to stop, name a remedy, call no compiler and leave the results as they were
refuses() {
  local n=$1 before; shift; before=$(state "$1")
  if ! prove "$@" && [ ! -s "$calls" ] && grep -q 'Use a new OUT_DIR' "$work/log" && [ "$before" = "$(state "$1")" ]; then pass "$n"; else fail "$n"; fi
}
# changed NAME FILE: refuses after a change of the file, and goes on once the file is back
changed() {
  cp -p "$2" "$work/saved"; echo '# changed' >> "$2"; refuses "a change of $1" "$out"
  cp -p "$work/saved" "$2"; goes_on "$1 as before" "$out"
}

out=$work/out
if prove "$out" && [ -x "$out/python" ]; then pass "a new folder"; else fail "a new folder"; fi
goes_on "the same again" "$out"
touch "$repo/src/main.rs"; goes_on "only a new date" "$out"
changed "the compiler of Python" "$repo/src/main.rs"
changed "the runtime" "$repo/runtime/src/lib.rs"
changed "script/" "$repo/script/src/lib.rs"
changed "Rattle's library" "$R/library/std/src/lib.rt"
changed "Rattle's logic" "$R/logic/checker/src/A.antt"
changed "Rattle's compiler" "$R/build/rattle"
changed "prove.sh" "$repo/scripts/prove.sh"
echo 'fn c() {}' > "$repo/src/new.rs"; refuses "a new source file" "$out"
rm "$repo/src/new.rs"; mv "$repo/runtime/src/lib.rs" "$repo/runtime/src/lib2.rs"; refuses "a renamed source file" "$out"
mv "$repo/runtime/src/lib2.rs" "$repo/runtime/src/lib.rs"
export OPT_LEVEL=-O0; refuses "another OPT_LEVEL" "$out"; unset OPT_LEVEL
mkdir -p "$R/examples/other/src"; echo 'fn main() { }' > "$R/examples/other/src/main.rs"
export CRATE_DIR=examples/other; refuses "another CRATE_DIR" "$out"
export THEOREM_NAME=other; refuses "another CRATE_DIR and THEOREM_NAME" "$out"; unset CRATE_DIR
refuses "another THEOREM_NAME" "$out"; unset THEOREM_NAME
goes_on "all as before" "$out"

# Results without a record, as the script left them before it kept one
cp -a "$out" "$work/unrecorded"; rm "$work"/unrecorded/*.inputs; refuses "results without a record" "$work/unrecorded"

# A run that stopped goes on, but not with other sources
export FAIL_AT=theorem
if prove "$work/half"; then fail "a step that fails"; else pass "a step that fails"; fi; unset FAIL_AT
cp -a "$work/half" "$work/half2"
if prove "$work/half" && ! grep -q '^contracts' "$calls" && cmp -s "$work/half/python" "$out/python"; then pass "a run goes on where it stopped"; else fail "a run goes on where it stopped"; fi
echo '// changed' >> "$repo/src/main.rs"; echo '// changed' >> "$repo/runtime/src/lib.rs"
refuses "a run that stopped, with other sources" "$work/half2"

# Without what was made from the old sources, the rest can stay
(cd "$out" && rm -rf python* rt.* script.*)
if prove "$out" && ! grep -q -- '--crate-name std' "$calls" && prove "$work/fresh" && cmp -s "$out/python" "$work/fresh/python"; then
  pass "new sources, after deleting the old results"; else fail "new sources, after deleting the old results"; fi

# compile.sh reuses the proofs of the library, which have to be of the runtime in RATTLE_DIR
printf '#!/bin/bash\necho "fn main() { 1; }"\n' > "$work/compiler"; chmod +x "$work/compiler"; export RATTLE_PYTHON=$work/compiler
echo 'print(1)' > "$work/one.py"
compile() { : > "$calls"; "$repo/scripts/compile.sh" "$R" "$out" "$work/one.py" "$work/one" > "$work/log" 2>&1; }
before=$(state "$out")
if compile && [ -x "$work/one" ] && [ "$before" = "$(state "$out")" ]; then pass "compile.sh"; else fail "compile.sh"; fi
echo '// changed' >> "$R/examples/python-runtime/src/lib.rs"; rm "$work/one"
if ! compile && [ ! -s "$calls" ] && [ ! -e "$work/one" ] && [ "$before" = "$(state "$out")" ]; then pass "compile.sh with another runtime"; else fail "compile.sh with another runtime"; fi
exit $failed
