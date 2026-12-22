#!/bin/bash
# usage: bench/pyperformance.sh compile BENCHMARKS FOLDER COMMAND...
#        bench/pyperformance.sh time BENCHMARKS FOLDER [REFERENCE]
#
# Compiles programs of pyperformance, the benchmark suite of Python, and times
# them beside CPython. BENCHMARKS is the folder pyperformance/data-files/benchmarks
# of a checkout of https://github.com/python/pyperformance, and the executables go
# into FOLDER. NAMES sets which programs: all below, unless you set it.
#
# COMMAND compiles one program, and gets its name and that of the executable. It is
#   scripts/compile.sh RATTLE_DIR PROOFS_DIR --path PACKAGES    with the proof
#   scripts/quick.sh COMPILER --path PACKAGES                   with rustc
# where PACKAGES has the three packages that the programs crypto_pyaes, genshi and
# tomli_loads need: pip install --target PACKAGES pyaes==1.6.1 genshi==0.7.12 tomli==2.1.0
#
# The second form prints the shortest of five runs of each benchmark, for the
# executable and for REFERENCE, which is python3 unless you name another. Both use
# lib/pyperf.py in place of pyperf, so that they are measured in the same way. Set
# PYTHONPATH to PACKAGES for the reference.
set -uo pipefail
usage() { awk 'NR > 1 && /^#/ { sub(/^# ?/, ""); print; next } NR > 1 { exit }' "$0"; exit 2; }
[ $# -ge 3 ] || usage
repo=$(cd "$(dirname "$0")/.." && pwd) mode=$1 benchmarks=$(cd "$2" && pwd); mkdir -p "$3"; folder=$(cd "$3" && pwd); shift 3
names=${NAMES:-async_generators bpe_tokeniser btree chaos comprehensions coroutines crypto_pyaes decimal_pi deepcopy
  deltablue fannkuch float generators genshi go hexiom json_dumps json_loads logging mdp meteor_contest nbody nqueens pidigits
  pprint pyflate raytrace regex_effbot richards richards_super scimark spectral_norm telco tomli_loads
  typing_runtime_protocols}
case $mode in
  compile)
    [ $# -gt 0 ] || usage
    failed=0
    for name in $names; do
      # The program is copied, as all are called run_benchmark.py. Its data stays where it is.
      work=$(mktemp -d); ln -s "$benchmarks/bm_$name/data" "$work/data"; cp "$benchmarks/bm_$name/run_benchmark.py" "$work/bm_$name.py"
      sources=$folder/sources/$name; rm -rf "$sources"; mkdir -p "$folder/sources"; mv "$work" "$sources"
      "$@" "$sources/bm_$name.py" "$folder/$name" || { echo "$name: failed"; failed=1; }
    done
    # Only pyperf.py, not the rest of lib/, which would hide the library of the reference
    mkdir -p "$folder/sources/pyperf"; cp "$repo/lib/pyperf.py" "$folder/sources/pyperf/"
    exit $failed ;;
  time)
    reference=${1:-python3}
    for name in $names; do
      [ -x "$folder/$name" ] || { echo "$name isn't in $folder" >&2; continue; }
      { "$folder/$name" --values=5 2>&1 > /dev/null | sed 's/^/ours: /'
        PYTHONPATH=$folder/sources/pyperf:${PYTHONPATH:-} "$reference" "$folder/sources/$name/bm_$name.py" --values=5 2>&1 > /dev/null | sed 's/^/reference: /'; }
    done | awk -F': ' '
      $3 !~ / ms$/ { print; next }
      $1 == "ours" { ours[$2] = $3 + 0; next }
      { their = $3 + 0; if (!($2 in ours)) next
        if (!n++) printf "%-26s %12s %12s %8s\n", "benchmark", "ours, ms", "CPython, ms", "faster"
        printf "%-26s %12.5g %12.5g %7.2fx\n", $2, ours[$2], their, their / ours[$2]; sum += log(their / ours[$2]); fflush() }
      END { if (n) printf "geometric mean of %d: %.2fx\n", n, exp(sum / n) }' ;;
  *) usage ;;
esac
