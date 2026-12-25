#!/usr/bin/env bats
# write_when_ready retries the server's `snapshot-not-ready` answer and nothing else (#639).

setup() {
  repo=$(cd "$BATS_TEST_DIRNAME/../.." && pwd)
  mkdir "$BATS_TEST_TMPDIR/stubs"
  calls="$BATS_TEST_TMPDIR/calls"
  # Answers call N with the file answer.N, or with the last one there is.
  cat >"$BATS_TEST_TMPDIR/stubs/curl" <<SH
#!/bin/sh
echo call >>"$calls"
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
  answer 1 503 "$not_ready"
  answer 2 503 "$not_ready"
  answer 3 202 '{"input_version":7}'
  run write_when_ready -X PUT http://portal/x
  [ "$status" -eq 0 ]
  [ "$output" = '{"input_version":7}' ]
  [ "$(wc -l <"$calls")" -eq 3 ]
}

@test "another 503 fails at once with its status and body" {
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
