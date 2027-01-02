#!/usr/bin/env bats
# Run bats tests/shell/free-ports.bats from the checkout root with Bash and standard Unix tools.
# The suite exercises python3. Exit 0 means every case passed. Inspect the named case on
# failure.

setup() {
  source "$BATS_TEST_DIRNAME/../../scripts/fixtures/free-ports.sh"
  python3 -c 'import socket, time
s = socket.create_server(("127.0.0.1", 0)); print(s.getsockname()[1], flush=True); time.sleep(60)' >"$BATS_TEST_TMPDIR/port" 3>&- &
  SERVER=$!
  while [ ! -s "$BATS_TEST_TMPDIR/port" ]; do sleep 0.05; done
  TAKEN=$(cat "$BATS_TEST_TMPDIR/port")
}

teardown() {
  kill "$SERVER" 2>/dev/null || true
}

@test "a port that something answers on is named" {
  run require_free_ports "127.0.0.1:$TAKEN"
  [ "$status" -eq 1 ]
  [[ "$output" == "127.0.0.1:$TAKEN is taken"* ]]
}

@test "ports that nothing answers on pass" {
  kill "$SERVER"
  wait "$SERVER" || true
  run require_free_ports "127.0.0.1:$TAKEN"
  [ "$status" -eq 0 ]
  [ -z "$output" ]
}
