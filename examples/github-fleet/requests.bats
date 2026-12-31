#!/usr/bin/env bats
# Run with bats examples/github-fleet/requests.bats and the README prerequisites.

setup() {
  sample=$BATS_TEST_DIRNAME
  work=$BATS_TEST_TMPDIR/fleet
}

@test "omitting the service never prepares a fleet request" {
  run bash "$sample/run.sh" prepare "$work"
  [ "$status" -eq 2 ]
  [[ $output == *"prepare NEW_DIR SERVICE"* ]]
  [ ! -e "$work" ]
  run bash "$sample/run.sh" prepare "$work" orders all
  [ "$status" -eq 2 ]
  [ ! -e "$work" ]
  run bash "$sample/interop.sh" orders
  [ "$status" -eq 2 ]
  [[ $output == *"usage:"* ]]
}

@test "reject an oversized answer before admission and accept only one valid batch" {
  bash "$sample/run.sh" prepare "$work" payments
  response=$BATS_TEST_TMPDIR/reply.json
  jq --slurpfile briefs "$work/review.json" '
    {requestId:$briefs[0][0].requestId, answers:map(select(.entity == "service:payments"))}
  ' "$sample/responses.json" >"$response"
  # Trailing whitespace is valid JSON. Only the byte limit should reject it.
  printf '%-65537s' "$(cat "$response")" >"$response.large"
  run bash "$sample/run.sh" trial "$work" "$response.large"
  [ "$status" -ne 0 ]
  [[ $output == *"oversize response"* ]]
  [ ! -e "$work/portal/assessments" ]
  bash "$sample/run.sh" trial "$work" "$response"
  file=$work/portal/assessments/response/service/payments.yaml
  cp "$file" "$BATS_TEST_TMPDIR/accepted"
  run bash "$sample/run.sh" trial "$work" "$response"
  [ "$status" -eq 2 ]
  [[ $output == *"already reviewed"* ]]
  cmp "$file" "$BATS_TEST_TMPDIR/accepted"
}
