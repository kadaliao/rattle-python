#!/bin/bash
# usage: scripts/prove.sh RATTLE_DIR OUT_DIR [PHASE...]
#
# Compiles the Python compiler and the runtime of compiled programs with Rattle,
# with the crate that runs strings of Python code (script/), and proves all three.
# It leaves the verified compiler in OUT_DIR/python, and what scripts/compile.sh
# needs in OUT_DIR.
#
# RATTLE_DIR is the rattle/ folder of a Rattle checkout at commit 3237c149, with
# the compiler built in build/rattle. The script first copies src/ to
# RATTLE_DIR/examples/python/src, runtime/src/ to
# RATTLE_DIR/examples/python-runtime/src and script/src/ to
# RATTLE_DIR/examples/python-script/src, because the executable records the
# paths of its sources for panic messages, and these paths give the same bytes as
# the release.
#
# The phases are list, logic, interfaces, contracts, library, python, bodies and
# verdict. With none given, all of them run. A step that finished is skipped
# when you run the script again, so that a run can go on where it stopped. For
# that, OUT_DIR/*.inputs records what the steps were given: the sources, Rattle's
# compiler and library, this script and its settings. If any of it changed, the
# script stops rather than reuse old results, and leaves them as they are. Use a
# new OUT_DIR then, or delete the files that it names.
#
# OPT_LEVEL sets how much the executable is optimized: -O3, unless you set it to -O0 to -O2.
#
# Each step calls the compiler with the arguments that Rattle's bazel/proofs.bzl,
# logic.bzl and rules.bzl give it. THREADS sets how many threads a proof uses.
set -euo pipefail
if [ $# -lt 2 ]; then awk 'NR > 1 && /^#/ { sub(/^# ?/, ""); print; next } NR > 1 { exit }' "$0"; exit 2; fi
repo=$(cd "$(dirname "$0")/.." && pwd)
R=$(cd "$1" && pwd) out=$(realpath -m "$2"); shift 2
compiler=$R/build/rattle
[ -x "$compiler" ] || { echo "$compiler isn't there: build Rattle's compiler first" >&2; exit 1; }
[ $# -gt 0 ] || set -- list logic interfaces contracts library python bodies verdict
# The folder of the crate in RATTLE_DIR, and the name of its theorem. scripts/compile.sh and
# demo/catch-a-bug.sh change them.
crate_dir=${CRATE_DIR:-examples/python} theorem_name=${THEOREM_NAME:-python}
runtime_dir=${RUNTIME_DIR:-examples/python-runtime} script_dir=examples/python-script
THREADS=${THREADS:-$(nproc)} OPT_LEVEL=${OPT_LEVEL--O3}
export LC_ALL=C GLIBC_TUNABLES=glibc.malloc.top_pad=67108864:glibc.malloc.hugetlb=1:glibc.malloc.tcache_count=1000
cd "$R"
# What the crates are made from: this repository, or the copies in RATTLE_DIR if CRATE_DIR is set.
python_src=$repo/src runtime_src=$repo/runtime/src script_src=$repo/script/src
[ -z "${CRATE_DIR:-}" ] || python_src=$crate_dir runtime_src=$runtime_dir/src script_src=$script_dir/src
copy_sources() {
  [ -z "${CRATE_DIR:-}" ] || return 0
  rm -rf examples/python/src "$runtime_dir/src" "$script_dir/src"; mkdir -p examples/python "$runtime_dir" "$script_dir"
  cp -R "$repo/src" examples/python/src; cp -RL "$repo/runtime/src" "$runtime_dir/src"
  # Links to files of src/ become copies.
  cp -RL "$repo/script/src" "$script_dir/src"
}
mkdir -p "$out"
say() { echo "== $(date +%T) $*"; }
# OrbStack's Rosetta prints a harmless line about DT_STRTAB each time the compiler starts.
quiet() { grep -v OrbStack "$1" | head -"${LINES_MAX:-60}" | cut -c1-400; }

LIBS="core os access global alloc heap std rt"
# SCRIPT=1 says that the program in CRATE_DIR uses script/. The compiler doesn't.
# PARTS names the crates that a large program is split into, the one with the types first.
used=$LIBS script= parts=${PARTS:-}
if [ -n "${SCRIPT:-}" ]; then script=" script" used="$LIBS script"; fi
used="$used $parts"
declare -A DEPS=([core]="" [os]="core" [access]="core os" [global]="core" [alloc]="core global" [heap]="core access os"
  [std]="core access alloc global heap os" [rt]="core std" [script]="core std rt" [python]="core std rt$script")
# Every library crate below each crate
declare -A BELOW=([core]="" [os]="core" [access]="core os" [global]="core" [alloc]="core global" [heap]="core os access"
  [std]="core os access global alloc heap" [rt]="core os access global alloc heap std" [script]="core os access global alloc heap std rt"
  [python]="core os access global alloc heap std rt$script")
declare -A DEPTH=([core]=2 [os]=1 [access]=0 [global]="" [alloc]=6 [heap]=4 [std]=9 [rt]="" [script]="" [python]="")
declare -A CONST=([rt]=1 [script]=1 [python]=1 [alloc]=1 [heap]=1 [std]=1)
declare -A UNPROVED=([core]="any-outline-unproved mem-unproved object-unproved slice-disjoint-unproved"
  [alloc]="alloc-unproved object-unproved vec-unproved"
  [std]="error-unproved object-unproved rc-object-counts-unproved string-unproved sync-arc-object-counts-unproved")
for part in $parts; do
  DEPS[$part]=${DEPS[python]} BELOW[$part]=${BELOW[python]} CONST[$part]=1 DEPTH[$part]=""
  [ "$part" = "${parts%% *}" ] || { DEPS[$part]+=" ${parts%% *}" BELOW[$part]+=" ${parts%% *}"; }
done
DEPS[python]+=" $parts" BELOW[python]+=" $parts"
is_part() { case " $parts " in *" $1 "*) return 0 ;; *) return 1 ;; esac; }
folder() { if is_part "$1"; then echo "$crate_dir/$1"; return; fi; case $1 in python) echo "$crate_dir" ;; rt) echo "$runtime_dir" ;; script) echo "$script_dir" ;; *) echo "library/$1" ;; esac; }
root() { case $1 in python) echo "$crate_dir/src/main.rs" ;; rt | script | p[0-9]*) echo "$(folder "$1")/src/lib.rs" ;; *) echo "library/$1/src/lib.rt" ;; esac; }
each() { local option=$1 ext=$2 c; shift 2; for c; do echo "$option" "$out/$c.$ext"; done; }

# The logic libraries, as folder and name, each after those it uses
libraries() {
  sed -En '/name = "(compiler|stated)_logic"/,/^\)/ s|.*"//(.*)": "(.*)",|\1 \2|p' bazel/BUILD.bazel |
    sed 's|^antt:std|antt/lib|; s|^antt:native|antt/lib/native|; s|^antt:reals|antt/lib/reals|; s|^antt:|antt/port/|; s|^logic/linux/table|build/call-table|'
  echo "antt/lib/native-text text
logic/checker RattleChecker
logic/linux/descriptors RattleLinuxDescriptors
logic/reordering RattleReordering"
  [ "$1" = logic ] || echo "logic/linux/host RattleLinuxHost"
}
hashes() {
  libraries "$1" | while read -r folder library; do
    files=$(find -L "$folder/src" -name '*.antt' -printf '%P\n' | sort)
    bash bazel/hash_library.sh "$library" "$folder/src" $files
  done > "$out/$1.hashes"
}

# digest FOLDER...: one hash of the names and the contents of the files in the folders
digest() {
  local folder
  for folder; do
    [ -d "$folder" ] || { echo "$folder isn't there" >&2; return 1; }
    (cd "$folder" && find -L . -type f -print0 | sort -z | xargs -0 -r sha256sum)
  done | sha256sum | cut -d' ' -f1
}
file_digest() { sha256sum < "$1" | cut -d' ' -f1; }
# guard NAME WHAT INPUTS PATTERN...: goes on if OUT_DIR/NAME.inputs has the same INPUTS, or if nothing
# in OUT_DIR was made from others: no file there matches a PATTERN.
guard() {
  local record=$out/$1.inputs what=$2 inputs=$3 pattern old=(); shift 3
  [ ! -e "$record" ] || [ "$(cat "$record")" != "$inputs" ] || return 0
  for pattern; do
    old+=($(find "$out" -mindepth 1 -maxdepth 1 -name "$pattern" ! -name '*.inputs' ! -name programs -printf '%f\n'))
  done
  if [ ${#old[@]} -gt 0 ]; then
    if [ -e "$record" ]; then echo "$out has results from before a change of $what:"; diff "$record" <(echo "$inputs") | grep '^[<>]' || true
    else echo "$out has results, but no record of $what that they were made from."; fi
    echo "Use a new OUT_DIR, or delete these there first: $*"
    exit 1
  fi >&2
  # compile.sh makes hard links to the records, so a new one takes the place of the old.
  echo "$inputs" > "$record.new"; mv -f "$record.new" "$record"
}
check_inputs() {
  local folder library folders=() of_library of_runtime of_script of_python
  while read -r folder library; do folders+=("$folder/src"); done < <(libraries linux)
  # In assignments of their own, so that a failure stops the script
  of_library=$(digest library "${folders[@]}"); of_runtime=$(digest "$runtime_src")
  of_script=$(digest "$script_src"); of_python=$(digest "$python_src")
  guard library "Rattle or this script" "compiler $(file_digest "$compiler")
library $of_library
steps $(cat bazel/BUILD.bazel bazel/hash_library.sh "$repo/scripts/prove.sh" | sha256sum | cut -d' ' -f1)" '*'
  guard rt "the runtime" "runtime $of_runtime" 'rt.*' 'script.*' 'python*' 'p[0-9]*.*' "$theorem_name.theorem*"
  guard script "script/" "script $of_script" 'script.*' 'python*' 'p[0-9]*.*' "$theorem_name.theorem*"
  guard python "the program" "crate $crate_dir
theorem $theorem_name
source $of_python
settings OPT_LEVEL=$OPT_LEVEL WHOLE_PROGRAM=${WHOLE_PROGRAM:-} SCRIPT=${SCRIPT:-} PARTS=$parts" 'python*' 'p[0-9]*.*' "$theorem_name.theorem*"
}

# run OUTPUT STEP CRATE LOGIC ARGUMENT...: a step that checks proofs. AnTT trusts the cache beside
# its output, so the cache is emptied first.
run() {
  local output=$out/$1 step=$2 crate=$3 logic=$4 t; shift 4
  [ ! -e "$output.done" ] || { echo "   have $(basename "$output")"; return 0; }
  rm -rf "$output" "$output.cache"; mkdir -p "$output.cache"; [ "$step" != logic ] || mkdir "$output"
  [ "$step" != logic ] || [ "$logic" = logic ] || { cp -RL "$out/checked_logic/." "$output"; chmod -R u+w "$output"; }
  local words=()
  while read -r folder library; do words+=(--logic "$library=$folder/src"); done < <(libraries "$logic")
  t=$(date +%s)
  if "$compiler" "$step" --crate-name "$crate" --output "$output" --threads "$THREADS" --logic-hashes "$out/$logic.hashes" \
    "${words[@]}" "$@" > "$output.log" 2>&1; then
    touch "$output.done"; echo "   $(date +%T) $(basename "$output") ok $(($(date +%s) - t))s"
  else
    echo "   $(date +%T) $(basename "$output") FAILED $(($(date +%s) - t))s"; quiet "$output.log"; return 1
  fi
}
# plain OUTPUT STEP CRATE ARGUMENT...: a step without proofs
plain() {
  local output=$out/$1 step=$2 crate=$3; shift 3
  [ ! -s "$output" ] || return 0
  local own=(); [ "$crate" = python ] || own=(--library-crates "$crate")
  "$compiler" "$step" --crate-name "$crate" "${own[@]}" --threads 2 --output "$output" "$@" > "$output.log" 2>&1 ||
    { echo "   $(basename "$output") FAILED"; quiet "$output.log"; rm -f "$output"; return 1; }
}
specs() { # the files that a crate's contracts step reads
  local f; cd "$(folder "$1")"
  find -L specs lemmas proofs/Impls.antt proofs/Impls -name '*.antt' 2> /dev/null | sort | while read -r f; do
    case $f in specs/*) n=${f#specs/};; lemmas/*) n=Lemmas/${f#lemmas/};; *) n=../$f;; esac
    echo --antt "$n=$(folder "$1")/$f"; done; cd "$R"; }
proofs() { local f; cd "$(folder "$1")"; find -L proofs -name '*.antt' 2> /dev/null | sort | while read -r f; do echo --antt "${f#proofs/}=$(folder "$1")/$f"; done; cd "$R"; }
source_options() { each --interface rti ${DEPS[$1]}; [ -z "${CONST[$1]:-}" ] || each --codegen-interface rtc ${DEPS[$1]}; }
depth() { [ -z "${DEPTH[$1]}" ] || echo --max-type-depth "${DEPTH[$1]}"; }
own_library() { [ "$1" = python ] || echo --library-crates "$1"; }
theorem() {
  local c=$1 m name=$1 extra=()
  [ "$c" != python ] || name=$theorem_name
  for m in ${UNPROVED[$c]:-}; do extra+=(--unproved-module "$m"); done
  [ "$c" = python ] || extra+=(--sliced)
  run "$name.theorem" theorem "$c" logic $(own_library "$c") --checked-logic "$out/checked_logic" $(depth "$c") $(source_options "$c") \
    $(each --contracts contracts ${BELOW[$c]}) $([ "$c" = python ] || each --contracts contracts "$c") \
    "${extra[@]}" $(proofs "$c") --untracked "$(root "$c")"
}

check_inputs
copy_sources
for phase; do
  say "$phase"
  case $phase in
    list) hashes logic; hashes linux
      n=$(wc -l < "$out/logic.hashes")
      if diff <(sed '1d; s/^pub const HASHES: &str = "//; /^";$/d' build/compiler/proving/logic-hashes/src/lib.rt) \
        <(head -n $((n - 4)) "$out/logic.hashes") > /dev/null; then
        echo "   the first $((n - 4)) logic libraries match the compiler's list"
      else
        echo "   the logic libraries don't match the compiler's list: is the compiler built from this checkout?"
      fi ;;
    logic) run checked_logic logic checked_logic logic
      THREADS=1 run checked_linux_logic logic checked_linux_logic linux ;;
    interfaces) for c in $LIBS script $parts python; do
        plain "$c.rti" interface "$c" $(each --interface rti ${DEPS[$c]}) $(each --codegen-interface rtc ${DEPS[$c]}) \
          --codegen-output "$out/$c.rtc" "$(root "$c")"
      done; echo "   $(ls "$out"/*.rti | wc -l) interfaces" ;;
    contracts) for c in $LIBS script $parts; do
        run "$c.contracts" contracts "$c" logic --library-crates "$(echo ${BELOW[$c]} "$c" | tr ' ' ,)" \
          --checked-logic "$out/checked_logic" $(depth "$c") $(source_options "$c") $(each --contracts contracts ${BELOW[$c]}) \
          $(specs "$c") --untracked "$(root "$c")"
      done ;;
    python) theorem python ;;
    library) for c in $LIBS script $parts; do theorem "$c"; done ;;
    bodies) for c in $LIBS script $parts python; do
        plain "$c.rtb" bodies "$c" $(each --interface rti ${DEPS[$c]}) $(each --codegen-interface rtc ${DEPS[$c]}) \
          --export-output "$out/$c.rtg" "$(root "$c")"
      done; echo "   $(ls "$out"/*.rtb | wc -l) bodies" ;;
    verdict) run python.verdict verdict python linux $OPT_LEVEL ${WHOLE_PROGRAM:+--whole-program} --checked-logic "$out/checked_linux_logic" \
        $(each --bodies rtb $used python) $(each "" theorem $used python)
      install -m 755 "$out/python.verdict" "$out/python"
      echo "   $out/python"; echo "   sha256 $(sha256sum "$out/python" | cut -d' ' -f1)" ;;
    *) echo "no phase called $phase" >&2; exit 2 ;;
  esac
done
say done
