#!/bin/bash
# usage: scripts/quick.sh COMPILER [OPTION...] PROGRAM.py [EXECUTABLE]
#
# Compiles a Python program with rustc in place of Rattle. That takes seconds and
# works on any system that rustc knows, but it proves nothing. COMPILER is the
# rattle-python executable, and the options are those that it takes. The
# executable is called like the program unless you name it.
#
# The runtime and the crate that runs strings are compiled the first time, into build/ beside scripts/.
# OPT_LEVEL is 3 unless you set it.
set -euo pipefail
if [ $# -lt 2 ]; then awk 'NR > 1 && /^#/ { sub(/^# ?/, ""); print; next } NR > 1 { exit }' "$0"; exit 2; fi
repo=$(cd "$(dirname "$0")/.." && pwd) level=${OPT_LEVEL:-3}
compiler=$1; shift
options=()
while [ $# -gt 0 ]; do
  case $1 in
    --path | --include) options+=("$1" "$2"); shift 2 ;;
    --*) options+=("$1"); shift ;;
    *) break ;;
  esac
done
program=$1 target=${2:-$(basename "$1" .py)}
built=$repo/build/opt$level runtime=$repo/build/opt$level/librt.rlib script=$repo/build/opt$level/libscript.rlib
library() { rustc --edition 2024 --cap-lints allow -C opt-level="$level" --crate-type rlib "$@"; }
if [ ! -e "$runtime" ] || [ -n "$(find "$repo/runtime/src" -newer "$runtime")" ]; then
  mkdir -p "$built"
  library --crate-name rt -o "$runtime" "$repo/runtime/src/lib.rs"
fi
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
"$compiler" --lib "$repo/lib" ${options[@]+"${options[@]}"} "$program" > "$work/main.rs"
# What runs the Python code in a string is only for programs that do so.
extern=()
if grep -q script:: "$work/main.rs"; then
  if [ ! -e "$script" ] || [ "$runtime" -nt "$script" ] || [ -n "$(find -L "$repo/script/src" -newer "$script")" ]; then
    library --crate-name script --extern "rt=$runtime" -o "$script" "$repo/script/src/lib.rs"
  fi
  extern=(--extern "script=$script")
fi
rustc --edition 2024 --cap-lints allow -C opt-level="$level" "$work/main.rs" --extern "rt=$runtime" ${extern[@]+"${extern[@]}"} -o "$target"
