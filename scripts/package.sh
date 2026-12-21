#!/bin/bash
# usage: scripts/package.sh EXECUTABLE RATTLE_DIR VERSION
#
# Makes dist/rattle-python-VERSION-x86_64-linux.tar.gz and dist/SHA256SUMS from
# the verified EXECUTABLE that scripts/prove.sh left. RATTLE_DIR is the rattle/
# folder of the checkout that built it, whose license and notices go into
# THIRD_PARTY/, with those of the projects in its library.
set -euo pipefail
if [ $# -ne 3 ]; then awk 'NR > 1 && /^#/ { sub(/^# ?/, ""); print; next } NR > 1 { exit }' "$0"; exit 2; fi
repo=$(cd "$(dirname "$0")/.." && pwd)
executable=$1 R=$(cd "$2" && pwd) version=$3
name=rattle-python-$version
stage=$(mktemp -d); trap 'rm -rf "$stage"' EXIT
d=$stage/$name
mkdir -p "$d/THIRD_PARTY/rattle/rattle"
install -m 755 "$executable" "$d/rattle-python"
cp "$repo"/{README.md,README.zh-CN.md,LICENSE,NOTICE} "$d/"
cp -R "$repo/lib" "$repo/runtime" "$repo/script" "$repo/src" "$repo/scripts" "$repo/tests" "$repo/bench" "$d/"
find "$d" \( -name __pycache__ -o -name .DS_Store \) -prune -exec rm -rf {} +
cp "$R/../LICENSE" "$R/../NOTICE" "$d/THIRD_PARTY/rattle/"
cp "$R/NOTICE" "$d/THIRD_PARTY/rattle/rattle/"
(cd "$R" && find library -path '*third_party*' -type f \
  \( -iname 'LICENSE*' -o -iname 'COPYING*' -o -iname 'COPYRIGHT*' -o -iname 'UNLICENSE*' -o -iname 'NOTICE*' \) -print0 |
  xargs -0 -I{} sh -c 'mkdir -p "$1/$(dirname "$2")" && cp "$2" "$1/$2"' _ "$d/THIRD_PARTY/rattle/rattle" {})
mkdir -p "$repo/dist"
if tar --version | grep -q GNU; then
  tar -C "$stage" --owner=0 --group=0 --numeric-owner --sort=name -czf "$repo/dist/$name-x86_64-linux.tar.gz" "$name"
else
  COPYFILE_DISABLE=1 tar -C "$stage" --no-xattrs --no-mac-metadata --uid 0 --gid 0 --uname '' --gname '' \
    -czf "$repo/dist/$name-x86_64-linux.tar.gz" "$name"
fi
cd "$repo/dist"
if command -v sha256sum > /dev/null; then sum=(sha256sum); else sum=(shasum -a 256); fi
"${sum[@]}" "$name-x86_64-linux.tar.gz" > SHA256SUMS
cat SHA256SUMS
echo "the executable: $("${sum[@]}" "$d/rattle-python" | cut -d' ' -f1)"
