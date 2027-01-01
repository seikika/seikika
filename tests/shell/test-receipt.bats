#!/usr/bin/env bats
# Run bats tests/shell/test-receipt.bats from the checkout root with Bash and standard Unix
# tools. Exit 0 means every case passed. Inspect the named case on failure.

setup() {
  runner="$BATS_TEST_DIRNAME/../../scripts/test-receipt.sh"
  export SEIKIKA_TEST_RECEIPTS="$BATS_TEST_TMPDIR/receipts"
  mkdir -p "$SEIKIKA_TEST_RECEIPTS" "$BATS_TEST_TMPDIR/deps"
}

program() {
  printf '#!/bin/sh\n%s\n' "$2" >"$BATS_TEST_TMPDIR/$1"
  chmod +x "$BATS_TEST_TMPDIR/$1"
}

@test "a child that writes to stderr leaves the result line whole" {
  program deps/conformance-1 'printf "test it_registers ... "; echo "sh replay; streams: customers" >&2; echo ok'
  run "$runner" "$BATS_TEST_TMPDIR/deps/conformance-1"
  [ "$status" -eq 0 ]
  [[ "$output" == *'streams: customers'* ]]
  [ "$(cat "$SEIKIKA_TEST_RECEIPTS/conformance-1")" = 'test it_registers ... ok' ]
}

@test "a failing test binary fails, and a second run is added to the first" {
  program deps/conformance-1 'echo "$1"; exit 3'
  run "$runner" "$BATS_TEST_TMPDIR/deps/conformance-1" one
  [ "$status" -eq 3 ]
  run "$runner" "$BATS_TEST_TMPDIR/deps/conformance-1" two
  [ "$(cat "$SEIKIKA_TEST_RECEIPTS/conformance-1")" = $'one\ntwo' ]
}

@test "a program that is no test binary leaves no receipt" {
  program tool 'echo hello'
  run "$runner" "$BATS_TEST_TMPDIR/tool"
  [ "$output" = hello ]
  [ -z "$(ls "$SEIKIKA_TEST_RECEIPTS")" ]
}

@test "a test binary that a test starts leaves no receipt" {
  program deps/inner-2 'echo "test inner ... ok"'
  program deps/outer-1 "$runner $BATS_TEST_TMPDIR/deps/inner-2 >/dev/null; echo 'test outer ... ok'"
  run "$runner" "$BATS_TEST_TMPDIR/deps/outer-1"
  [ "$status" -eq 0 ]
  [ "$(ls "$SEIKIKA_TEST_RECEIPTS")" = outer-1 ]
}

@test "test selection and fixture failures prevent a successful result" {
  cd "$BATS_TEST_DIRNAME/../.." || return
  run bash scripts/test-crates.sh --only
  [ "$status" -eq 2 ]
  [[ "$output" == *"usage:"* ]]
  printf '#!/bin/sh\necho "$*"\nexit 31\n' >"$BATS_TEST_TMPDIR/seikika"
  chmod +x "$BATS_TEST_TMPDIR/seikika"
  SEIKIKA_BIN_DIR="$BATS_TEST_TMPDIR" run bash scripts/port-acceptance.sh
  [ "$status" -eq 31 ]
  [ "$output" = "test packages/port/tests" ]
}
