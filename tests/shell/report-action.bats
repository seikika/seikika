#!/usr/bin/env bats
# Run bats tests/shell/report-action.bats from the checkout root with Bash and standard Unix
# tools. Exit 0 means every case passed. Inspect the named case on failure.

setup() {
  report_action="$BATS_TEST_DIRNAME/../../actions/report/run.sh"
  mkdir -p "$BATS_TEST_TMPDIR/bin" "$BATS_TEST_TMPDIR/checkout/.seikika"
  touch "$BATS_TEST_TMPDIR/checkout/.seikika/seikika.yaml"
  export SEIKIKA_BIN="$BATS_TEST_TMPDIR/bin"
  export INPUT_WORKING_DIRECTORY="$BATS_TEST_TMPDIR/checkout"
  export INPUT_MODE=ci INPUT_HTML=false INPUT_SKIP=runner
  export INPUT_PORTAL=.seikika INPUT_BASELINE=
  export RUNNER_TEMP="$BATS_TEST_TMPDIR"
  export GITHUB_OUTPUT="$BATS_TEST_TMPDIR/outputs"
  export GITHUB_STEP_SUMMARY="$BATS_TEST_TMPDIR/summary"
  export REPORT_ARGS="$BATS_TEST_TMPDIR/args"

  cat >"$SEIKIKA_BIN/seikika" <<'MOCK'
#!/bin/sh
printf '%s\n' "$@" >"$REPORT_ARGS"
while [ "$#" -gt 0 ]; do
  if [ "$1" = --verdict ]; then
    if [ -n "${MOCK_VERDICT:-}" ]; then
      cp "$MOCK_VERDICT" "$2"
    else
      printf '{\n  "result": "stale"\n}\n' >"$2"
    fi
    exit 1
  fi
  shift
done
exit 2
MOCK
  chmod +x "$SEIKIKA_BIN/seikika"
}

@test "the report action passes CI options and preserves a failing verdict for the final step" {
  run "$report_action"
  [ "$status" -eq 0 ]
  grep -Fx -- --ci "$REPORT_ARGS"
  grep -Fx -- runner "$REPORT_ARGS"
  grep -Fx -- .seikika/results.json "$REPORT_ARGS"
  grep -Fx 'result=stale' "$GITHUB_OUTPUT"
  grep -Fx 'exit-code=1' "$GITHUB_OUTPUT"
  grep -Fx '## Seikika report: stale' "$GITHUB_STEP_SUMMARY"
}

@test "an incomplete inventory still annotates an observed regression" {
  export MOCK_VERDICT="$BATS_TEST_TMPDIR/verdict.json"
  cat >"$MOCK_VERDICT" <<'JSON'
{
  "result": "incomplete",
  "regressions": [{"scorecard":"quality","entity":"service:a","message":"tested now fails"}]
}
JSON
  run "$report_action"
  [ "$status" -eq 0 ]
  [[ "$output" == *"::error title=Ratchet: quality::quality · service:a: tested now fails"* ]]
  grep -Fx 'result=incomplete' "$GITHUB_OUTPUT"
  grep -Fx 'exit-code=1' "$GITHUB_OUTPUT"
}

@test "invalid action inputs stop before an install, a report or a catalog read" {
  cd "$BATS_TEST_DIRNAME/../.." || return
  INPUT_FORMAT=json run bash actions/build-portal/run.sh
  [ "$status" -eq 2 ]
  [[ "$output" == *"format must be"* ]]
  INPUT_ORG=maybe run bash actions/catalog-check/run.sh
  [ "$status" -eq 2 ]
  [[ "$output" == *"org"* ]]
  SEIKIKA_VERSION=1 SEIKIKA_BIN="$BATS_TEST_TMPDIR" run bash actions/setup/run.sh
  [ "$status" -eq 2 ]
  [[ "$output" == *"either"* ]]
  run bash -c 'source actions/lib/portal.sh; prepare_portal test seikika "$1" .' _ "$BATS_TEST_TMPDIR"
  [ "$status" -eq 2 ]
  [[ "$output" == *"No seikika.yaml"* ]]
}
