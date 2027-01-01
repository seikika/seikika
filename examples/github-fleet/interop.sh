#!/usr/bin/env bash
# Compile outside the checkout. The only executed workflow step is a known
# preparation command, checked in full by verify-lock before path substitution.
# Usage: bash examples/github-fleet/interop.sh (no arguments). Requires gh aw
# v1.4.8 and the run.sh tools. TMPDIR selects where to retain the evidence.
# Exits 0 on success, 2 for usage and nonzero on tool or contract failure.
set -euo pipefail
umask 077
if (($#)); then
  echo 'usage: bash examples/github-fleet/interop.sh' >&2
  exit 2
fi
cd "$(dirname "$0")/../.."
sample=examples/github-fleet
work=$(mktemp -d)
echo "Local interoperability evidence in $work"
cp "$sample/workflows/fleet-review.md" "$work/"
(
  cd "$work" || exit 1
  gh aw compile --no-check-update --action-mode action \
    --action-tag 77d9990c6365a3aec005be071518ac236abafce5 fleet-review.md
) >"$work/compile.log" 2>&1 || {
  cat "$work/compile.log" >&2
  exit 1
}
grep -E 'warning:|Compiled [0-9]' "$work/compile.log" || true

verify_lock() {
  (cd "$sample" && cargo run --offline --locked --quiet -p seikika-model \
    --example github_fleet -- verify-lock "$1")
}
lock="$work/fleet-review.lock.yml"
verify_lock "$lock" >"$work/prepare.sh"
mkdir "$work/broken"
sed 's/seikika_run/other_request_id/g' "$lock" >"$work/broken/fleet-review.lock.yml"
if verify_lock "$work/broken/fleet-review.lock.yml" 2>"$work/broken.log"; then
  echo "Unexpectedly accepted a renamed dispatch input" >&2
  exit 1
fi
grep -q 'compiled dispatch does not match' "$work/broken.log"

# The demo checks the real preview, including approval and refusal of "all".
bash "$sample/run.sh" demo "$work/demo" >"$work/demo.log"
requested=$(jq -er '.inputs.service' "$work/demo/preview.json")
for service in "$requested" all; do
  run="$work/$service"
  mkdir -p "$run/agent"
  RUNNER_TEMP="$run" SERVICE="$service" SEIKIKA_RUN="local-$service" bash -eu "$work/prepare.sh"
  cmp "$run/fleet/review.json" "$run/agent/review.json"
  jq -e --arg service "$service" '
    if $service == "all" then length == 3
    else length == 1 and .[0].entity == "service:" + $service end
  ' "$run/agent/review.json" >/dev/null
  test ! -e "$run/agent/capture.json"
  if [[ $service != all ]]; then
    # Reject answers for the entire fleet when the requester selected one service.
    jq --slurpfile briefs "$run/agent/review.json" '{requestId:$briefs[0][0].requestId, answers:.}' \
      "$sample/responses.json" >"$run/extra.json"
    if bash "$sample/run.sh" trial "$run/fleet" "$run/extra.json" >"$run/refusal.log" 2>&1; then
      echo "Unexpectedly accepted out-of-scope assessments" >&2
      exit 1
    fi
    grep -q 'out-of-scope answer' "$run/refusal.log"
    test ! -e "$run/fleet/portal/assessments"
  else
    # Same subjects and rubric, different plan. Old answers must not count.
    if bash "$sample/run.sh" trial "$run/fleet" "$work/demo/responses.json" >"$run/replay.log" 2>&1; then
      echo "Unexpectedly accepted an earlier response" >&2
      exit 1
    fi
    grep -q 'another request' "$run/replay.log"
    test ! -e "$run/fleet/portal/assessments"
  fi
  # Substitute only the model response and Actions artifact transport.
  jq --slurpfile briefs "$run/agent/review.json" '
    ($briefs[0] | map(.entity)) as $ids |
    {requestId:$briefs[0][0].requestId, answers:map(select(.entity as $id | $ids | index($id)))}
  ' "$sample/responses.json" >"$run/responses.json"
  if [[ $service != all ]]; then
    cp -R "$run/fleet" "$run/tampered"
    packet=$(jq -er '.sources[0].sha256' "$run/tampered/export/plan.json")
    printf x >>"$run/tampered/export/$packet.json"
    if bash "$sample/run.sh" trial "$run/tampered" "$run/responses.json" >"$run/tampered.log" 2>&1; then
      echo "Unexpectedly accepted a modified observation packet" >&2
      exit 1
    fi
    grep -q 'observation digest mismatch' "$run/tampered.log"
    test ! -e "$run/tampered/portal/assessments"
  fi
  bash "$sample/run.sh" trial "$run/fleet" "$run/responses.json" >"$run/trial.log"
  jq -e '.offline and .http_reads == 0 and
    [.rows[].outcome] == ["unknown","fail","pass"]' "$run/fleet/rechecked.json" >/dev/null
  jq -e --slurpfile before "$run/fleet/before.json" \
    '.observationPlanSha256 == $before[0].observationPlanSha256 and .observationPlanSha256 != null' \
    "$run/fleet/after.json" >/dev/null
  jq -e --slurpfile expected "$work/demo/check.json" --arg service "$service" '
    def reviewed: .rubrics.response | map(select(.state == "fresh") | {entity,verdict,failing,unsure});
    reviewed == ($expected[0] | reviewed | map(select($service == "all" or .entity == "service:" + $service)))
  ' "$run/fleet/check.json" >/dev/null
  echo "PASS $service — $(jq '.answers | length' "$run/responses.json") fresh assessment(s)"
done
echo "PASS compiled dispatch and artifact settings"
echo "PASS offline SQL replay, governance scores and single-service approval preview"
echo "PASS renamed input, excess answers, modified packet and replay refused"
