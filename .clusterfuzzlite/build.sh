#!/usr/bin/env bash
# ClusterFuzzLite build entrypoint, run inside .clusterfuzzlite/Dockerfile with no arguments.
# Builds every cargo-fuzz target in $SRC/seikika/fuzz and copies it to $OUT, each with a seed
# corpus ($OUT/TARGET_seed_corpus.zip) taken from the repository.
#
# Environment: SRC and OUT, which the ClusterFuzzLite builder sets. Needs cargo-fuzz (in the base
# image), a nightly toolchain (RUSTUP_TOOLCHAIN in the Dockerfile), find and zip.
# Exit status: 0 when every target and seed corpus is in $OUT; 1 when fuzz/ lists no target (so
# the build cannot pass with nothing to fuzz) or a seed listing is empty; otherwise the status of
# the command that failed.
# Tested by tests/shell/clusterfuzzlite-build.bats.
set -euo pipefail

cd "$SRC/seikika/fuzz"
listed=$(cargo fuzz list)
mapfile -t targets <<<"$listed"
if [ -z "$listed" ]; then
  echo "build.sh: fuzz/ has no fuzz targets" >&2
  exit 1
fi
cargo fuzz build -O
for target in "${targets[@]}"; do
  cp "target/x86_64-unknown-linux-gnu/release/$target" "$OUT/"
done

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# seed NAME FILE...: zip the files as $OUT/NAME_seed_corpus.zip, numbered so that files with the
# same name in different directories are all kept. An empty FILE (an empty listing) is no file.
seed() {
  local name=$1 n=0
  shift
  if [ -z "${1:-}" ]; then
    echo "build.sh: no seed files for $name" >&2
    exit 1
  fi
  mkdir "$work/$name"
  for file in "$@"; do
    n=$((n + 1))
    cp "$file" "$work/$name/$n-$(basename "$file")"
  done
  (cd "$work/$name" && zip -q "$OUT/${name}_seed_corpus.zip" ./*)
}

seed cel seeds/cel/*
found=$(find ../examples ../crates/seikika-connect-core/tests/fixtures -name '*.ndjson' -size -64k | sort)
mapfile -t messages <<<"$found"
seed ingest "${messages[@]}"
found=$(find ../examples -maxdepth 2 -name seikika.yaml -size -64k | sort)
mapfile -t manifests <<<"$found"
seed manifest "${manifests[@]}"
