#!/usr/bin/env bash
# Lay out $SB for round 4 from a checkout of Seikika, its built programs, and round 1's materials.
#   prepare.sh <seikika commit> <directory with the built programs>
# Needs $ROUND1 (default /srv/sb), laid out by ../setup-ab/README.md §7, with src/backstage and proxy.env.
set -euo pipefail
commit=$1 built=$2
SB=${SB:-/srv/sb4} ROUND1=${ROUND1:-/srv/sb}
here=$(cd "$(dirname "$0")" && pwd)
repo=$(git -C "$here" rev-parse --show-toplevel)
for old in src releases downloads; do
  [ ! -e "$SB/$old" ] || { echo "$SB/$old exists: remove it first" >&2; exit 1; }
done
mkdir -p "$SB/src/seikika" "$SB/downloads/seikika" "$SB/downloads/backstage" "$SB/runs"
version=$("$built/seikika" --version | awk '{print $2}')
releases=$SB/releases/seikika/seikika/releases/download/v$version
mkdir -p "$releases"
cp "$ROUND1/proxy.env" "$SB/machine.env" # run.sh writes proxy.env, which up.sh reads

# Seikika: the same paths go as in round 1, which hold earlier attempts at this task.
git -C "$repo" archive "$commit" | tar x -C "$SB/src/seikika"
(
  cd "$SB/src/seikika"
  rm -rf experiments .seikika/results.json docs/research-log .seikika/benchmarks examples/acme-live examples/backstage-migration docs/design/local-simulation.md
  rm -f .seikika/author-benchmark/assessments/benchmark-claim-fit/proposal/setup-ab*.yaml
  # The comparison page reports the earlier rounds, so that section goes too.
  sed -i '/^## Compare the effort to set up a portal$/,/^## Read the product benchmarks$/{/^## Read/!d}' \
    npm/site/src/content/docs/compare/backstage.md
  for id in D01M83RDWQ5EVKY5SFHDWAD5HFH D01M83RDWR52WVNER0MV5T84NSX D01M857ZB3FZJZWX8G3BF5W1RNR \
    D01M885TA0R4HCZTVDSG9F0PHDQ D01M91JC11SHN4M9K4K4T60AV3Q D01MAPQAEXD8QH27C5F1V53771M \
    D01MAQGVGVNZBAKN6TP66T6MYNZ; do
    rm "docs/decisions/$id.md"
  done
)
[ -z "$(grep -rlE 'setup-ab-?[0-9]*/' "$SB/src/seikika")" ] || { echo "earlier rounds are named in the source" >&2; exit 1; }
# One archive per program with its checksum, packed as a release packs them. The machine gets the CLI's. The rest
# are where `seikika install` looks for them, under mirror.py.
target=x86_64-unknown-linux-gnu
for program in "$built"/seikika "$built"/seikika-*; do
  name=$(basename "$program")
  case $name in *.d | seikika-connector-maintainer | seikika-surface-echo) continue ;; esac
  [ "$name" != seikika ] || name=seikika-cli
  pack=$(mktemp -d)
  mkdir "$pack/$name-$target"
  cp "$repo/README.md" "$repo/LICENSE-MIT" "$pack/$name-$target/"
  strip -o "$pack/$name-$target/$(basename "$program")" "$program"
  tar cJf "$releases/$name-$target.tar.xz" -C "$pack" "$name-$target"
  (cd "$releases" && sha256sum "$name-$target.tar.xz" >"$name-$target.tar.xz.sha256")
  rm -r "$pack"
done
cp "$releases/seikika-cli-$target.tar.xz" "$SB/downloads/seikika/"

# Backstage: the release, with the guide and two links.
cp -r "$ROUND1/src/backstage" "$SB/src/backstage"
cp "$here/../guides/backstage-catalog-files.md" "$SB/src/backstage/docs/getting-started/catalog-files.md"
python3 "$here/link_guide.py" "$SB/src/backstage/docs"
