#!/bin/bash
# usage: scripts/compile.sh RATTLE_DIR PROOFS_DIR PROGRAM.py [EXECUTABLE]
#
# Compiles a Python program to a verified Linux executable, called like the
# program unless you name it.
#
# RATTLE_DIR is as for scripts/prove.sh, and PROOFS_DIR is the OUT_DIR where that
# script ran: this one reuses the proofs of the standard library there, and the
# compiler PROOFS_DIR/python. KEEP=1 keeps the Rattle code, in
# RATTLE_DIR/examples/compiled-PROGRAM/src.
set -euo pipefail
if [ $# -lt 3 ]; then awk 'NR > 1 && /^#/ { sub(/^# ?/, ""); print; next } NR > 1 { exit }' "$0"; exit 2; fi
repo=$(cd "$(dirname "$0")/.." && pwd)
rattle=$(cd "$1" && pwd) proofs=$(cd "$2" && pwd) program=$3
name=$(basename "$program" .py); name=${name//[^A-Za-z0-9_]/_}
target=$(realpath -m "${4:-$name}")
crate=examples/compiled-$name work=$proofs/programs/$name
started=$(date +%s)

rm -rf "$work"; mkdir -p "$work" "$rattle/$crate/src"
clean() { rm -rf "$work"; [ -n "${KEEP:-}" ] || rm -rf "${rattle:?}/$crate"; }
trap clean EXIT
"${RATTLE_PYTHON:-$proofs/python}" --emit "$program" > "$work/main.rs"
cp "$work/main.rs" "$repo/runtime/rt.rs" "$rattle/$crate/src/"

# The proofs of the standard library, as hard links.
for f in "$proofs"/*; do
  case $(basename "$f") in python* | programs) ;; *) cp -al "$f" "$work/";; esac
done
if ! CRATE_DIR=$crate "$repo/scripts/prove.sh" "$rattle" "$work" interfaces python bodies verdict > "$work/prove.txt" 2>&1; then
  cat "$work/prove.txt" >&2; exit 1
fi
install -m 755 "$work/python" "$target"
echo "$target: compiled and verified in $(($(date +%s) - started)) s"
