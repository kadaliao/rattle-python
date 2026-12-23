#!/bin/bash
# usage: demo/catch-a-bug.sh RATTLE_DIR OUT_DIR
#
# Puts the out-of-bounds read in demo/bug.patch into a copy of the compiler
# and asks Rattle to prove the copy, which fails at that line. OUT_DIR must hold
# a finished run of scripts/prove.sh, whose checked logic and library contracts
# this reuses. If rustc is installed, the same copy is then built as ordinary
# Rust, which compiles and runs as if nothing were wrong.
set -uo pipefail
if [ $# -ne 2 ]; then awk 'NR > 1 && /^#/ { sub(/^# ?/, ""); print; next } NR > 1 { exit }' "$0"; exit 2; fi
repo=$(cd "$(dirname "$0")/.." && pwd)
R=$(cd "$1" && pwd) out=$(cd "$2" && pwd) || exit 1
copy=examples/python-bug work=$out/programs/python-bug
rm -rf "${R:?}/$copy"; mkdir -p "$R/$copy"; cp -R "$repo/src" "$R/$copy/"
patch -s -p1 -d "$R/$copy" < "$repo/demo/bug.patch" || exit 1
# The proofs that it reuses, as hard links, in a folder of its own like the programs of scripts/compile.sh
rm -rf "$work"; mkdir -p "$work"
tmp=; trap 'rm -rf "$work" ${tmp:+"$tmp"}' EXIT
for f in "$out"/*; do
  case $(basename "$f") in python* | programs) ;; *) cp -al "$f" "$work/" || exit 1 ;; esac
done

echo "The bug, in src/main.rs:"
echo
grep -A 4 "// The bug:" "$R/$copy/src/main.rs"
echo
echo "Rattle:"
if CRATE_DIR=$copy THEOREM_NAME=bug LINES_MAX=${LINES_MAX:-8} "$repo/scripts/prove.sh" "$R" "$work" python; then
  echo "Rattle proved the copy with the bug, which it shouldn't have."
  exit 1
fi

if command -v rustc > /dev/null; then
  echo
  echo "rustc:"
  tmp=$(mktemp -d)
  rustc --edition 2024 --cap-lints allow -O "$R/$copy/src/main.rs" -o "$tmp/python-bug" && echo "   compiled"
  echo 'print("hello")' > "$tmp/hello.py"
  echo '   $ python-bug hello.py > main.rs'
  "$tmp/python-bug" --lib "$repo/lib" "$tmp/hello.py" > "$tmp/main.rs" 2> "$tmp/err"; code=$?
  sed 's/^/   /' "$tmp/err"
  echo "   exit status $code"
fi
