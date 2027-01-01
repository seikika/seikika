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

@test "SQL refuses duplicate and stale controls and preserves a missing observation" {
  cd "$BATS_TEST_TMPDIR"
  cp "$sample/roster.json" .
  query=$(cat "$sample/governance.sql")
  check=(seikika sql --budget 0 --standard governance
    --source roster="$sample/roster-source.json" --source controls="$sample/controls-source.json")
  jq '. + [.[0]]' "$sample/controls.json" >controls.json
  run "${check[@]}" -- "$query"
  [ "$status" -eq 2 ]
  [[ $output == *"duplicate subject"* ]]
  jq '.[0].revision="stale"' "$sample/controls.json" >controls.json
  run "${check[@]}" -- "$query"
  [ "$status" -eq 2 ]
  [[ $output == *"nonempty text subject"* ]]
  jq '.[0].owner_team=" " | .[1].approvals=0 | .[1].requires_ci=true' "$sample/controls.json" >controls.json
  run "${check[@]}" -- "$query"
  [ "$status" -eq 1 ]
  jq -e '[.rows[] | [.subject,.outcome]] == [
    ["service:archive","unknown"],["service:orders","fail"],["service:payments","fail"]
  ]' <<<"$output"
}

@test "governance distinguishes a blank owner from an unobserved owner" {
  cd "$BATS_TEST_TMPDIR"
  jq '.[0] as $base |
    ["", " \t\r\n", "\u000b\f", "\u0085\u00a0", "\u2003\u3000", null, "ledger"]
    | to_entries | map(. as $case | $base | .repo += ($case.key | tostring)
      | .owner_team = $case.value)' "$sample/controls.json" >controls.json
  jq 'map({repo, revision})' controls.json >roster.json
  run seikika sql --budget 0 --standard governance \
    --source roster="$sample/roster-source.json" --source controls="$sample/controls-source.json" \
    -- "$(cat "$sample/governance.sql")"
  [ "$status" -eq 1 ]
  jq -e '[.rows[].outcome] == ["fail","fail","fail","fail","fail","unknown","pass"]' <<<"$output"
}

@test "an edited capture cannot supply evidence for a trial" {
  bash "$sample/run.sh" prepare "$work" orders
  jq '.capture.results[0].outcome="pass"' "$work/capture.json" >"$work/changed.json"
  mv "$work/changed.json" "$work/capture.json"
  run seikika sql --budget 0 --replay "$work/capture.json"
  [ "$status" -eq 2 ]
  [[ $output == *"damaged SQL capture"* ]]
  run bash "$sample/run.sh" trial "$work" "$sample/responses.json"
  [ "$status" -ne 0 ]
  [[ $output == *"capture.json: FAILED"* ]]
  [ ! -e "$work/portal/assessments" ]
}
