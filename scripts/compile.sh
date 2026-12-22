#!/bin/bash
# usage: scripts/compile.sh RATTLE_DIR PROOFS_DIR [OPTION...] PROGRAM.py [EXECUTABLE]
#
# Compiles a Python program, with the modules that it imports, to a verified
# Linux executable, called like the program unless you name it. The options are
# those of the compiler: --big-ints, --trace, --why, --path DIR and --include MODULE.
#
# RATTLE_DIR is as for scripts/prove.sh, and PROOFS_DIR is the OUT_DIR where that
# script ran: this one reuses the proofs of the standard library and the runtime
# there, and the compiler PROOFS_DIR/python. The proof of a program with more than
# PART_LINES lines of Rattle code, 30000 if you don't set it, is made in parts of
# that size, since each needs memory for all its code at once. KEEP=1 keeps the Rattle code, in
# RATTLE_DIR/examples/compiled-PROGRAM/src.
set -euo pipefail
if [ $# -lt 3 ]; then awk 'NR > 1 && /^#/ { sub(/^# ?/, ""); print; next } NR > 1 { exit }' "$0"; exit 2; fi
repo=$(cd "$(dirname "$0")/.." && pwd)
rattle=$(cd "$1" && pwd) proofs=$(cd "$2" && pwd); shift 2
options=() PART_LINES=${PART_LINES:-30000}
while [ $# -gt 0 ]; do
  case $1 in
    --path | --include) options+=("$1" "$2"); shift 2 ;;
    --*) options+=("$1"); shift ;;
    *) break ;;
  esac
done
program=$1
name=$(basename "$program" .py); name=${name//[^A-Za-z0-9_]/_}
target=$(realpath -m "${2:-$name}")
crate=examples/compiled-$name work=$proofs/programs/$name
started=$(date +%s)

rm -rf "$work"; mkdir -p "$work" "$rattle/$crate/src"
clean() { rm -rf "$work"; [ -n "${KEEP:-}" ] || rm -rf "${rattle:?}/$crate"; }
trap clean EXIT
"${RATTLE_PYTHON:-$proofs/python}" --lib "$repo/lib" --parts "$PART_LINES" ${options[@]+"${options[@]}"} "$program" > "$rattle/$crate/src/main.rs"
# A large program comes as several crates, each after a line `//% NAME`.
parts=
if grep -q '^//% ' "$rattle/$crate/src/main.rs"; then
  parts=$(sed -n 's|^//% \(p[0-9]*\)$|\1|p' "$rattle/$crate/src/main.rs" | tr '\n' ' ')
  for part in $parts; do mkdir -p "$rattle/$crate/$part/src"; done
  mv "$rattle/$crate/src/main.rs" "$work/all.txt"
  awk -v d="$rattle/$crate" '/^\/\/% / { f = d "/" ($2 == "main" ? "" : $2 "/") "src/" ($2 == "main" ? "main.rs" : "lib.rs"); next } { print > f }' "$work/all.txt"
  rm "$work/all.txt"
fi

# The proofs of the standard library and the runtime, as hard links.
for f in "$proofs"/*; do
  case $(basename "$f") in python* | programs) ;; *) cp -al "$f" "$work/";; esac
done
# Only a program that runs strings needs the crate for that.
script=; ! grep -rq script:: "$rattle/$crate" || script=1
phases="interfaces python bodies verdict"; [ -z "$parts" ] || phases="interfaces contracts library python bodies verdict"
if ! CRATE_DIR=$crate SCRIPT=$script PARTS=${parts% } "$repo/scripts/prove.sh" "$rattle" "$work" $phases > "$work/prove.txt" 2>&1; then
  cat "$work/prove.txt" >&2; exit 1
fi
install -m 755 "$work/python" "$target"
echo "$target: compiled and verified in $(($(date +%s) - started)) s"
