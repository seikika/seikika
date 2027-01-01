#!/usr/bin/env bats
# Run bats tests/shell/gitlab-acceptance.bats from the checkout root with Bash and standard Unix
# tools. The suite exercises bash, sed. Exit 0 means every case passed. Inspect the named case
# on failure.

setup() {
  driver="$BATS_TEST_TMPDIR/trap.sh"
  # Exercise the harness's shell options and trap without starting GitLab.
  sed '/^cd /,$d' "$BATS_TEST_DIRNAME/../../scripts/gitlab-acceptance.sh" >"$driver"
}

@test "expected GitLab refusals preserve the status without logging FAIL" {
  cat >>"$driver" <<'SH'
set +e
OUT=$(printf 'refused'; exit 2)
CODE=$?
set -e
[ "$CODE" = 2 ] && [ "$OUT" = refused ]
SH
  run bash "$driver"
  [ "$status" -eq 0 ]
  [[ "$output" != *FAIL* ]]
}

@test "an unexpected failure still logs the line and exit status" {
  expected_line=$(($(wc -l <"$driver") + 2))
  cat >>"$driver" <<'SH'
OUT=diagnostic
(exit 7)
SH
  run bash "$driver"
  [ "$status" -eq 7 ]
  [[ "$output" == "FAIL: line $expected_line exited 7; last output: diagnostic" ]]
}
