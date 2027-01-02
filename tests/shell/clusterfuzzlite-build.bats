#!/usr/bin/env bats
# Run bats tests/shell/clusterfuzzlite-build.bats from the checkout root with Bash and standard
# Unix tools. The suite exercises bash, cargo, zip. Exit 0 means every case passed. Inspect the
# named case on failure.

# .clusterfuzzlite/build.sh against a stub `cargo` that lists $FUZZ_TARGETS and "builds" each
# one as an empty file, in a copy of the layout it reads.
setup() {
  build="$BATS_TEST_DIRNAME/../../.clusterfuzzlite/build.sh"
  export SRC="$BATS_TEST_TMPDIR/src" OUT="$BATS_TEST_TMPDIR/out"
  mkdir -p "$SRC/seikika/fuzz/seeds/cel" "$SRC/seikika/examples/a" "$SRC/seikika/examples/b" \
    "$SRC/seikika/crates/seikika-connect-core/tests/fixtures" "$OUT" "$BATS_TEST_TMPDIR/bin"
  printf 'entity.name == "a"' >"$SRC/seikika/fuzz/seeds/cel/one.cel"
  printf 'apiVersion: seikika.com/v1alpha1\n' >"$SRC/seikika/examples/a/seikika.yaml"
  printf '{"type":"record"}\n' >"$SRC/seikika/examples/a/github.ndjson"
  printf '{"type":"delete"}\n' >"$SRC/seikika/examples/b/github.ndjson"
  printf '{"type":"register"}\n' >"$SRC/seikika/crates/seikika-connect-core/tests/fixtures/x.ndjson"
  cat >"$BATS_TEST_TMPDIR/bin/cargo" <<'SH'
#!/usr/bin/env bash
set -euo pipefail
case "$*" in
  "fuzz list")
    [ -z "${FUZZ_LIST_FAILS:-}" ] || exit 3
    for t in $FUZZ_TARGETS; do echo "$t"; done
    ;;
  "fuzz build -O")
    mkdir -p target/x86_64-unknown-linux-gnu/release
    for t in $FUZZ_TARGETS; do : >"target/x86_64-unknown-linux-gnu/release/$t"; done
    ;;
  *) exit 64 ;;
esac
SH
  chmod +x "$BATS_TEST_TMPDIR/bin/cargo"
  PATH="$BATS_TEST_TMPDIR/bin:$PATH"
}

@test "build.sh copies every listed target and zips a seed corpus for each" {
  FUZZ_TARGETS="cel ingest manifest" run bash "$build"
  [ "$status" -eq 0 ]
  for t in cel ingest manifest; do [ -f "$OUT/$t" ]; done
  [ "$(unzip -Z1 "$OUT/cel_seed_corpus.zip")" = "1-one.cel" ]
  # Both github.ndjson files are kept.
  [ "$(unzip -Z1 "$OUT/ingest_seed_corpus.zip" | sort | tr '\n' ' ')" = "1-x.ndjson 2-github.ndjson 3-github.ndjson " ]
  [ "$(unzip -Z1 "$OUT/manifest_seed_corpus.zip")" = "1-seikika.yaml" ]
}

@test "build.sh fails when fuzz/ has no targets" {
  FUZZ_TARGETS="" run bash "$build"
  [ "$status" -eq 1 ]
  [[ "$output" == *"fuzz/ has no fuzz targets"* ]]
  [ -z "$(ls -A "$OUT")" ]
}

@test "build.sh stops when cargo fuzz list fails" {
  FUZZ_TARGETS="cel" FUZZ_LIST_FAILS=1 run bash "$build"
  [ "$status" -eq 3 ]
  [ -z "$(ls -A "$OUT")" ]
}

@test "build.sh fails when a seed listing is empty" {
  rm "$SRC/seikika/examples/a/seikika.yaml"
  FUZZ_TARGETS="cel ingest manifest" run bash "$build"
  [ "$status" -eq 1 ]
  [[ "$output" == *"no seed files for manifest"* ]]
}
