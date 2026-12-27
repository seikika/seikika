#!/usr/bin/env bash
# Lay out Seikika's side in $SB: its source for the agents, its CLI, and a stand-in for the release of its other programs.
#   pack.sh CHECKOUT BUILT       BUILT is the directory cargo wrote the programs to
set -euo pipefail
checkout=$1 built=$2
SB=${SB:-/srv/j}
target=x86_64-unknown-linux-gnu
source=${SB:?}/src/seikika
version=$("$built/seikika" --version | awk '{print $2}')
release=$SB/releases/seikika/seikika/releases/download/v$version
[ ! -e "$source" ] || { echo "$source exists: move it away first" >&2 && exit 1; }
mkdir -p "$source" "$release" "$SB/downloads/seikika" "$SB/downloads/backstage"
git -C "$checkout" archive HEAD | tar x -C "$source"
# What names this comparison, an earlier one or its results. An agent must not read what is measured.
hidden=(experiments docs/research-log docs/decisions docs/design/local-simulation.md examples/acme-live examples/backstage-migration
  .seikika/results.json .seikika/benchmarks .seikika/author-benchmark .seikika/guards/detached-server.yaml)
for path in "${hidden[@]}"; do rm -r "${source:?}/$path"; done
sed -i '/^## Compare the effort to set up a portal$/,/^## Read the product benchmarks$/{/^## Read/!d}' \
  "$source/npm/site/src/content/docs/compare/backstage.md"
if grep -rlE "setup(-signin)?-ab" "$source"; then echo "these files name a setup comparison" >&2 && exit 1; fi
pack() {
  local name work
  name=$(basename "$1")
  [ "$name" != seikika ] || name=seikika-cli
  work=$(mktemp -d)
  mkdir "$work/$name-$target"
  strip -o "$work/$name-$target/$(basename "$1")" "$1"
  tar cJf "$release/$name-$target.tar.xz" -C "$work" "$name-$target"
  (cd "$release" && sha256sum "$name-$target.tar.xz" >"$name-$target.tar.xz.sha256")
}
export XZ_OPT=-1
for program in "$built/seikika" "$built"/seikika-connector-*; do
  case $program in *.d | *maintainer | *echo) ;; *) pack "$program" ;; esac
done
cp "$release/seikika-cli-$target.tar.xz" "$SB/downloads/seikika/"
ls "$release"
