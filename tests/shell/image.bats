#!/usr/bin/env bats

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
