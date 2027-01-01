#!/usr/bin/env bats
# Run bats tests/shell/gitlab-harness.bats from the checkout root with Bash and standard Unix
# tools. The suite exercises curl, sha256sum. Exit 0 means every case passed. Inspect the named
# case on failure.

setup() {
  export GITLAB_HARNESS_DIR="$BATS_TEST_TMPDIR/state" SEIKIKA_BIN_DIR="$BATS_TEST_TMPDIR"
  unset GITLAB_ROOT_TOKEN
  mkdir "$BATS_TEST_TMPDIR/bin"
  # Both containers exist. The runner's jobs see directory $MOUNT, and once `stale` exists an
  # older directory at the same path until a restart. $FAIL names a command that fails.
  export DOCKER="$BATS_TEST_TMPDIR/bin/docker" MOUNT="$BATS_TEST_TMPDIR" FAIL=none
  export CALLS="$BATS_TEST_TMPDIR/calls" STALE="$BATS_TEST_TMPDIR/stale"
  cat >"$DOCKER" <<'EOF'
#!/bin/sh
echo "$*" >>"$CALLS"
# As the real one does. Otherwise the program that writes the input can fail on a closed pipe.
case "$*" in "exec -i "*) cat >/dev/null ;; esac
[ "$1" != "$FAIL" ] || exit 1
case "$*" in
  "inspect -f "*) echo "$MOUNT" ;;
  "restart "*) rm "$STALE" ;;
  *" stat -c %i /seikika/bin") if [ -e "$STALE" ]; then echo old; else stat -c %i "$MOUNT"; fi ;;
esac
EOF
  chmod +x "$DOCKER"
  cat >"$BATS_TEST_TMPDIR/bin/curl" <<'EOF'
#!/bin/sh
case "$*" in *"@-"*) cat >/dev/null ;; esac
case "$*" in
  */runners/all*) printf '[{"id": 7, "description": "seikika-harness"}, {"id": 8, "description": "other"}]' ;;
  */runners/8) exit 22 ;;
  */user/runners*) printf '{"token": "runner-token"}' ;;
  *) printf 200 ;;
esac
EOF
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

@test "start and up start stopped containers and keep a runner of this checkout" {
  "$harness" start
  grep -Fx "start seikika-gitlab" "$CALLS"
  "$harness" up
  grep -Fx "start seikika-gitlab-runner" "$CALLS"
  ! grep -E "^(run|rm|restart) " "$CALLS" || return 1
}

@test "up replaces a runner that mounts another checkout's binaries" {
  export MOUNT=/another/checkout/target/debug
  run "$harness" up
  [ "$status" -eq 0 ]
  [[ "$output" == *"its jobs run the binaries in $MOUNT, not $BATS_TEST_TMPDIR"* ]]
  grep -Fx "rm -f -v seikika-gitlab-runner" "$CALLS"
  grep -F -- "run -d --name seikika-gitlab-runner --network host -v $BATS_TEST_TMPDIR:/seikika/bin:ro" "$CALLS"
  ! grep -Fx "rm -f -v seikika-gitlab" "$CALLS" || return 1
}

@test "up restarts a runner whose mounted directory was deleted and built again" {
  touch "$STALE"
  "$harness" up
  grep -Fx "restart seikika-gitlab-runner" "$CALLS"
  ! grep -E "^(run|rm) " "$CALLS" || return 1
}

@test "up stops when Docker cannot remove a runner of another checkout" {
  export MOUNT=/another/checkout/target/debug FAIL=rm
  run "$harness" up
  [ "$status" -ne 0 ]
  ! grep "^run " "$CALLS" || return 1
}

@test "up says when the mounted directory has no seikika" {
  run "$harness" up
  [[ "$output" == *"no seikika in $BATS_TEST_TMPDIR"* ]]
  touch "$BATS_TEST_TMPDIR/seikika"
  chmod +x "$BATS_TEST_TMPDIR/seikika"
  run "$harness" up
  [[ "$output" != *"no seikika"* ]]
}
