#!/usr/bin/env bash
# Lay out $SB for round 3 from a checkout of Seikika, its built programs, and round 1's materials.
#   prepare.sh <seikika commit> <directory with the built programs>
# Needs $ROUND1 (default /srv/sb), laid out by ../setup-ab/README.md §7, with src/backstage,
# downloads/seikika/openfga and proxy.env.
set -euo pipefail
commit=$1 built=$2
SB=${SB:-/srv/sb3} ROUND1=${ROUND1:-/srv/sb}
here=$(cd "$(dirname "$0")" && pwd)
repo=$(git -C "$here" rev-parse --show-toplevel)
mkdir -p "$SB/src/seikika" "$SB/downloads/seikika" "$SB/downloads/backstage" "$SB/runs"
cp "$ROUND1/proxy.env" "$SB/proxy.env"

# Seikika: the same paths go as in round 1, which hold earlier attempts at this task.
git -C "$repo" archive "$commit" | tar x -C "$SB/src/seikika"
(
  cd "$SB/src/seikika"
  rm -rf experiments docs/research-log .seikika/benchmarks examples/acme-live examples/backstage-migration docs/design/local-simulation.md
  rm -f .seikika/author-benchmark/assessments/benchmark-claim-fit/proposal/setup-ab*.yaml
  # The comparison page reports the earlier rounds, so that section goes too.
  sed -i '/^## Compare the effort to set up a portal$/,/^## Read the product benchmarks$/{/^## Read/!d}' \
    npm/site/src/content/docs/compare/backstage.md
  for id in D01M83RDWQ5EVKY5SFHDWAD5HFH D01M83RDWR52WVNER0MV5T84NSX D01M857ZB3FZJZWX8G3BF5W1RNR \
    D01M885TA0R4HCZTVDSG9F0PHDQ D01M91JC11SHN4M9K4K4T60AV3Q D01MAPQAEXD8QH27C5F1V53771M; do
    rm "docs/decisions/$id.md"
  done
)
# One archive per program, packed as a release packs them.
target=x86_64-unknown-linux-gnu
for program in "$built"/seikika "$built"/seikika-*; do
  name=$(basename "$program")
  case $name in *.d | seikika-connector-maintainer | seikika-surface-echo) continue ;; esac
  [ "$name" != seikika ] || name=seikika-cli
  pack=$(mktemp -d)
  mkdir "$pack/$name-$target"
  cp "$repo/README.md" "$repo/LICENSE-MIT" "$pack/$name-$target/"
  strip -o "$pack/$name-$target/$(basename "$program")" "$program"
  tar cJf "$SB/downloads/seikika/$name-$target.tar.xz" -C "$pack" "$name-$target"
  rm -r "$pack"
done
cp "$ROUND1/downloads/seikika/openfga" "$SB/downloads/seikika/openfga"

# Backstage: the release, with the guide and two links.
cp -r "$ROUND1/src/backstage" "$SB/src/backstage"
cp "$here/../guides/backstage-catalog-files.md" "$SB/src/backstage/docs/getting-started/catalog-files.md"
python3 "$here/link_guide.py" "$SB/src/backstage/docs"
