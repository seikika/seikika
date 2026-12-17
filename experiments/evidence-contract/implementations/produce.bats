#!/usr/bin/env bats

@test "the draft shell producer refuses arguments" {
  run bash "$BATS_TEST_DIRNAME/produce.sh" invalid
  [ "$status" -eq 2 ]
  [[ "$output" == *usage* ]]
}

@test "a broken request cannot produce a signature or leave a key behind" {
  export TMPDIR="$BATS_TEST_TMPDIR"
  run bash "$BATS_TEST_DIRNAME/produce.sh" <<<'{"op":"read"}'
  [ "$status" -eq 0 ]
  [ "$output" = '{"ok":false}' ]
  [ -z "$(ls -A "$TMPDIR")" ]
}
