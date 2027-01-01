#!/usr/bin/env bats
# Run bats tests/shell/image.bats from the checkout root with Bash and standard Unix tools. The
# suite exercises diff, sed. Exit 0 means every case passed. Inspect the named case on failure.

@test "The server image has every program that a release builds" {
  cd "$BATS_TEST_DIRNAME/../.."
  released=$(grep -l '^dist = true' crates/*/Cargo.toml | sed 's#crates/\(.*\)/Cargo.toml#\1#; s#^seikika-cli$#seikika#' | sort)
  [ -n "$released" ]
  run scripts/stage-image-archives.sh --list ""
  [ "$status" -eq 0 ]
  diff <(echo "$released") <(sort <<<"$output")
}

@test "An image that is built again for an old release keeps its programs" {
  run "$BATS_TEST_DIRNAME/../../scripts/stage-image-archives.sh" --list "" v0.19.0
  [ "$status" -eq 0 ]
  [[ "$output" == *seikika-connector-github* ]]
  [[ "$output" != *seikika-connector-gitlab* ]]
}

@test "missing rollback image or unpinned dashboard image stops before Docker" {
  cd "$BATS_TEST_DIRNAME/../.." || return
  run bash scripts/image-rollback-acceptance.sh previous
  [ "$status" -ne 0 ]
  [[ "$output" == *"NEW_IMAGE"* ]]
  echo 'FROM grafana/otel-lgtm:latest' >"$BATS_TEST_TMPDIR/Dockerfile"
  run bash -c 'source scripts/fixtures/grafana.sh; start_grafana_fixture "$1" "$1/work"' _ "$BATS_TEST_TMPDIR"
  [ "$status" -eq 1 ]
  [[ "$output" == *"digest-pinned"* ]]
  [ ! -d "$BATS_TEST_TMPDIR/work" ]
}
