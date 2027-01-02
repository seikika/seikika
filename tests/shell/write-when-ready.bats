#!/usr/bin/env bats
# Run bats tests/shell/write-when-ready.bats from the checkout root with Bash and standard Unix
# tools. The suite exercises curl, sed. Exit 0 means every case passed. Inspect the named case
# on failure.
# write_when_ready retries the server's `snapshot-not-ready` answer and nothing else (#639).

bats_require_minimum_version 1.5.0

setup() {
  repo=$(cd "$BATS_TEST_DIRNAME/../.." && pwd)
  mkdir "$BATS_TEST_TMPDIR/stubs"
  calls="$BATS_TEST_TMPDIR/calls"
  # Answers call N with the file answer.N, or with the last one there is.
  cat >"$BATS_TEST_TMPDIR/stubs/curl" <<SH
#!/bin/sh
printf '%s\\n' "\$*" >>"$calls"
n=\$(wc -l <"$calls")
while [ ! -f "$BATS_TEST_TMPDIR/answer.\$((n))" ]; do n=\$((n - 1)); done
cat "$BATS_TEST_TMPDIR/answer.\$((n))"
exit "\${CURL_EXIT:-0}"
SH
  printf '#!/bin/sh\n' >"$BATS_TEST_TMPDIR/stubs/sleep"
  chmod +x "$BATS_TEST_TMPDIR/stubs/"*
  PATH="$BATS_TEST_TMPDIR/stubs:$PATH"
  source "$repo/scripts/fixtures/write-when-ready.sh"
}

answer() { printf '%s\n%s' "$3" "$2" >"$BATS_TEST_TMPDIR/answer.$1"; }
not_ready='{"code":"snapshot-not-ready","detail":"catalog and permissions are synchronizing","status":503}'

@test "a write refused while the snapshot is published is sent again" {
  export WRITE_READY_SECONDS=5
  answer 1 503 "$not_ready"
  answer 2 503 "$not_ready"
  answer 3 202 '{"input_version":7}'
  run write_when_ready -X PUT http://portal/x
  [ "$status" -eq 0 ]
  [ "$output" = '{"input_version":7}' ]
  [ "$(wc -l <"$calls")" -eq 3 ]
  # Each attempt gets what is left of the five seconds.
  [[ "$(tail -n 1 "$calls")" =~ --max-time\ [1-5]\ .*\ -X\ PUT\ http://portal/x$ ]]
}

@test "another 503 fails at once with its status and body" {
  export WRITE_READY_SECONDS=5
  answer 1 503 '{"code":"missing-authorization-model","status":503}'
  run write_when_ready http://portal/x
  [ "$status" -eq 1 ]
  [[ "$output" == *'HTTP status 503'*'missing-authorization-model'* ]]
  [ "$(wc -l <"$calls")" -eq 1 ]
}

@test "a refused write fails at once with its status and body" {
  answer 1 403 '{"code":"forbidden","detail":"dave may not edit"}'
  run write_when_ready http://portal/x
  [ "$status" -eq 1 ]
  [[ "$output" == *'HTTP status 403'*'dave may not edit'* ]]
  [ "$(wc -l <"$calls")" -eq 1 ]
}

@test "another status fails at once even when its body names the code" {
  export WRITE_READY_SECONDS=5
  answer 1 500 "$not_ready"
  run write_when_ready http://portal/x
  [ "$status" -eq 1 ]
  [ "$(wc -l <"$calls")" -eq 1 ]
}

@test "a truncated success fails at once, on stderr" {
  answer 1 200 '{"input_ver'
  CURL_EXIT=18 run --separate-stderr write_when_ready http://portal/x
  [ "$status" -eq 1 ]
  [ -z "$output" ]
  [[ "$stderr" == *'curl exit 18, HTTP status 200'* ]]
  [ "$(wc -l <"$calls")" -eq 1 ]
}

@test "a server that never becomes ready fails when the time is up" {
  answer 1 503 "$not_ready"
  WRITE_READY_SECONDS=0 run write_when_ready http://portal/x
  [ "$status" -eq 1 ]
  [[ "$output" == *'HTTP status 503'*'snapshot-not-ready'* ]]
}

@test "a lost connection fails at once with curl's exit status" {
  answer 1 000 ''
  CURL_EXIT=7 run write_when_ready http://portal/x
  [ "$status" -eq 1 ]
  [[ "$output" == *'curl exit 7'* ]]
  [ "$(wc -l <"$calls")" -eq 1 ]
}

@test "a failure after a refusal says the portal was not ready before it" {
  export WRITE_READY_SECONDS=5
  answer 1 503 "$not_ready"
  answer 2 500 '{"code":"internal"}'
  run write_when_ready http://portal/x
  [ "$status" -eq 1 ]
  [[ "$output" == *'HTTP status 500, after 1 snapshot-not-ready answers'* ]]
}

@test "the registry smoke checks out every script the connectors smoke sources" {
  workflow="$repo/.github/workflows/crates-registry-smoke.yml"
  checkouts=$(grep -c '^ *scripts/m4-connectors-smoke.sh$' "$workflow")
  [ "$checkouts" -gt 0 ]
  sourced=$(sed -n 's/^source //p' "$repo/scripts/m4-connectors-smoke.sh")
  [ -n "$sourced" ]
  for script in $sourced; do
    [ "$(grep -c "^ *$script\$" "$workflow")" -eq "$checkouts" ]
  done
}
