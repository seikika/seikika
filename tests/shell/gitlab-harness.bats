#!/usr/bin/env bats

setup() {
  export GITLAB_HARNESS_DIR="$BATS_TEST_TMPDIR/state" SEIKIKA_BIN_DIR="$BATS_TEST_TMPDIR"
  unset GITLAB_ROOT_TOKEN
  export DOCKER=true
  mkdir "$BATS_TEST_TMPDIR/bin"
  printf '#!/bin/sh\nprintf 200\n' >"$BATS_TEST_TMPDIR/bin/curl"
  chmod +x "$BATS_TEST_TMPDIR/bin/curl"
  export PATH="$BATS_TEST_TMPDIR/bin:$PATH"
  harness="$BATS_TEST_DIRNAME/../../scripts/gitlab/harness.sh"
}

@test "setup returns a private file and reuses the instance credential" {
  file=$("$harness" up)
  [ "$file" = "$GITLAB_HARNESS_DIR/env" ]
  [ "$(stat -c %a "$file")" = 600 ]
  [ "$(stat -c %a "$GITLAB_HARNESS_DIR")" = 700 ]
  first=$(sha256sum "$file")
  [ "$("$harness" up)" = "$file" ]
  [ "$first" = "$(sha256sum "$file")" ]
  [ "$("$harness" env)" = "$file" ]
  export GITLAB_HARNESS_DIR="$BATS_TEST_TMPDIR/other"
  second=$("$harness" up)
  ! cmp -s "$file" "$second" || return 1
}

@test "setup refuses a shared state directory" {
  mkdir -m 755 "$GITLAB_HARNESS_DIR"
  run "$harness" up
  [ "$status" -ne 0 ]
  [ ! -e "$GITLAB_HARNESS_DIR/env" ]
}

@test "env refuses a mismatched URL and up rotates unversioned credentials" {
  file=$("$harness" up)
  run env GITLAB_PORT=8999 "$harness" env
  [ "$status" -ne 0 ]
  first=$(sha256sum "$file")
  rm "$GITLAB_HARNESS_DIR/credential-v2"
  [ "$("$harness" up)" = "$file" ]
  [ "$first" != "$(sha256sum "$file")" ]
}

@test "failed teardown preserves the credential file" {
  file=$("$harness" up)
  export DOCKER="$BATS_TEST_TMPDIR/bin/test-docker"
  printf '#!/bin/sh\ncase "$1" in info) exit 0;; ps) echo seikika-gitlab;; rm) exit 1;; esac\n' >"$DOCKER"
  chmod +x "$DOCKER"
  run "$harness" down
  [ "$status" -ne 0 ]
  [ -f "$file" ]
}
