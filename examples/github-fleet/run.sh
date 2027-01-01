#!/usr/bin/env bash
# Local rehearsal. No dispatch, model invocation or persistent portal writes.
# Usage: run.sh [demo|scale] [NEW_DIR] | prepare NEW_DIR SERVICE | trial DIR RESPONSE
# SERVICE is a roster alias or an explicit "all". See README.md for the toolchain
# (Bash, jq, GNU coreutils, cached Cargo dependencies and Seikika 0.22). SEIKIKA_RUN,
# GITHUB_RUN_ID and GITHUB_RUN_ATTEMPT bind a request when set. Exits 0 on
# success, 2 for usage or repeat submission, nonzero on validation or tool errors.
set -euo pipefail
umask 077
usage() {
  echo 'use [demo|scale] [NEW_DIR], prepare NEW_DIR SERVICE or trial DIR RESPONSE' >&2
  exit 2
}
mode=${1-demo}
response=responses.json
case "$mode" in
  trial)
    [[ $# == 3 && -n $2 && -n $3 ]] || usage
    work=$2
    response=$(realpath "$3")
    [[ ! -e $work/portal/assessments ]] || {
      echo "already reviewed" >&2
      exit 2
    }
    ;;
  demo | prepare | scale)
    if [[ $mode == prepare ]]; then
      [[ $# == 3 && -n $2 && -n $3 ]] || usage
    else
      [[ $# -le 2 ]] || usage
    fi
    work=${2:-$(mktemp -d)/fleet}
    mkdir -- "$work"
    ;;
  *) usage ;;
esac
work=$(cd "$work" && pwd)
cd "$(dirname "$0")"
export XDG_STATE_HOME="$work/state"
tool=(cargo run --manifest-path "$PWD/../../Cargo.toml" --offline --locked --quiet
  -p seikika-model --example github_fleet --)
source_dir=$PWD
sample=$PWD
# Exit 1 also covers legitimate fail/unknown rows. Check the envelope before
# accepting that status. A query or source error must stop the rehearsal.
governance() {
  local output=$1 status=0
  shift
  seikika sql --budget 0 "$@" >"$output" || status=$?
  ((status <= 1)) || return "$status"
  jq -e --argjson status "$status" '
    .http_reads == 0 and .incomplete == false and (.rows | length > 0)
    and .ok == ($status == 0) and (.ok == all(.rows[]; .outcome == "pass"))
  ' "$output" >/dev/null
}

replay() {
  governance "$1" --replay "$work/capture.json"
  jq -e --slurpfile original "$work/governance.json" '
    .offline == true and .rows == $original[0].rows
  ' "$1" >/dev/null
}

if [[ $mode == scale ]]; then
  source_dir="$work/synthetic"
  mkdir "$source_dir"
  for file in roster.json snapshots.json; do
    jq '[range(1000) as $i | .[$i % 3] | .repo += "-\($i)"]' "$file" >"$source_dir/$file"
  done
  jq '[range(1000) as $i | .[$i % 3] | select(. != null) | .repo += "-\($i)"]' \
    controls.json >"$source_dir/controls.json"
fi
if [[ $mode == trial ]]; then
  # Only trust the controller's own private directory. Give the reviewer a copy of review.json.
  pin=$(jq -er '.observationPlanSha256' "$work/before.json")
  cmp seikika.yaml "$work/portal/seikika.yaml"
  (cd "$work" && sha256sum -c review.sha256)
  replay "$work/rechecked.json"
  cmp "$work/replay.json" "$work/rechecked.json"
else
  mkdir "$work/portal"
  cp seikika.yaml "$work/portal/"
  seikika validate "$work/portal"
  (
    cd "$source_dir"
    governance "$work/governance.json" --metrics --standard governance \
      --source roster="$sample/roster-source.json" --source controls="$sample/controls-source.json" \
      --capture "$work/capture.json" -- "$(cat "$sample/governance.sql")"
  )
  replay "$work/replay.json"
  pin=$("${tool[@]}" "$source_dir" "$work")
fi
state="tree:$(sha256sum "$source_dir/roster.json" | cut -d' ' -f1)"
args=(--observations "$work/export/plan.json" --observations-sha256 "$pin"
  --observation-state "$state" --skip "seikika,seikika-assessments" -o json)
if [[ $mode != trial ]]; then
  seikika report "$work/portal" --collection require-existing "${args[@]}" >"$work/report.json"
  jq -e --slurpfile sql "$work/replay.json" '
    (.scores.readiness | map_values(.rules.governed)) ==
    ($sql[0].rows | map({key:.subject, value:.outcome}) | from_entries)
  ' "$work/report.json" >/dev/null
  limit=$(jq length "$source_dir/roster.json")
  seikika assess check "$work/portal" "${args[@]}" --queue --with-briefs --limit "$limit" \
    --run-manifest "$work/before.json" >"$work/queue.json"
  service=all
  if [[ $mode == prepare ]]; then service=$3; fi
  # A new plan always issues a distinct request, even for identical subjects.
  request=$(printf '%s\0' "$pin" "$service" "${SEIKIKA_RUN-}" "${GITHUB_RUN_ID-}" \
    "${GITHUB_RUN_ATTEMPT-}" | sha256sum | cut -d' ' -f1)
  jq -e --slurpfile roster "$source_dir/roster.json" --arg service "$service" --arg id "$request" '
    if (.queue | map(.brief.entity) | sort) != ($roster[0] | map("service:" + .repo) | sort)
    then error("incomplete review queue") else
    [.queue[].brief | select($service == "all" or .entity == "service:" + $service)
    | {requestId:$id, entity, subjectHash, rubricHash, facts, rubric}]
    | if length == 0 then error("unknown service") else . end end
  ' "$work/queue.json" >"$work/review.json"
  (cd "$work" && sha256sum review.json capture.json governance.json replay.json export/inputs.json >review.sha256)
  echo "Local evidence in $work"
  if [[ $mode == scale ]]; then
    jq -c 'range(0; length; 20) as $i | .[$i:$i+20]' "$work/review.json" >"$work/batches.ndjson"
    jq -es --slurpfile roster "$source_dir/roster.json" '
      length == 50 and all(length == 20) and
      (map(.[].entity) | sort) == ($roster[0] | map("service:" + .repo) | sort)
    ' "$work/batches.ndjson" >/dev/null
    jq -e 'def counts: group_by(.) | map({key:.[0], value:length}) | from_entries;
      .scores.readiness | map(.rules) |
      {tested:(map(.tested) | counts), restored:(map(.restored) | counts), governed:(map(.governed) | counts)} |
      if all(.[]; . == {"pass":334,"fail":333,"unknown":333}) then .
      else error("unexpected fleet results") end' "$work/report.json"
    echo "1,000 synthetic services in 50 batches. No assessments submitted."
    exit 0
  fi
  if [[ $mode == prepare ]]; then exit 0; fi
fi

if [[ $mode == demo ]]; then
  jq --arg id "$request" '{requestId:$id, answers:.}' responses.json >"$work/responses.json"
  response="$work/responses.json"
fi
# Keep the original portal clean until Seikika has verified the packet and
# every requested assessment. Failed candidates stay separate for inspection.
candidate=$(mktemp -d "$work/candidate.XXXXXXXX")
mkdir "$candidate/portal"
cp "$work/portal/seikika.yaml" "$candidate/portal/"
cp "$work/review.json" "$candidate/"
"${tool[@]}" "$candidate" "$response" "$(date -u +%FT%TZ)"
seikika assess check "$candidate/portal" "${args[@]}" --require-fresh \
  --run-manifest "$work/after.json" >"$work/check.json"
jq -e --arg pin "$pin" --slurpfile briefs "$work/review.json" '
  .invalid == {} and
  (.rubrics.response | map(select(.state == "fresh" and .observationTrace.planSha256 == $pin) | .entity) | sort)
  == ($briefs[0] | map(.entity) | sort)' "$work/check.json" >/dev/null
mv -T "$candidate/portal/assessments" "$work/portal/assessments"
if [[ $mode == trial ]]; then
  jq '.rubrics.response[] | {entity,state,verdict}' "$work/check.json"
  exit 0
fi
# Report success and freshness alone cannot establish the expected outcomes.
jq -e '.scores.readiness | map_values(.rules) | . == {
  "service:payments":{"tested":"pass","restored":"pass","governed":"pass"},
  "service:orders":{"tested":"fail","restored":"fail","governed":"fail"},
  "service:archive":{"tested":"unknown","restored":"unknown","governed":"unknown"}
}' "$work/report.json" >/dev/null
jq -e --arg pin "$pin" '
    .invalid == {} and (.rubrics.response | length == 3 and
    all(.state == "fresh" and .observationTrace.planSha256 == $pin) and
    (map({key:.entity, value:[.verdict,.failing,.unsure]}) | from_entries) == {
      "service:payments":["fail",["regression","ownership"],[]],
      "service:orders":["fail",["cutover"],[]],
      "service:archive":["unsure",[],["regression","cutover","ownership"]]
    })' "$work/check.json" >/dev/null
jq -r --slurpfile scores "$work/report.json" '
    .rubrics.response[] | .entity as $id |
    $scores[0].scores.readiness[$id].rules as $rules |
    [$id, "CI=" + $rules.tested, "restore=" + $rules.restored, "governance=" + $rules.governed,
     "review=" + .verdict, (.failing + .unsure | join(","))] | @tsv
' "$work/check.json"

# Derive the reserved Portal fixture so preview needs no live connectors.
mkdir -p "$work/action/fixtures"
cp action/seikika.yaml "$work/action/"
seikika validate "$work/action"
seikika describe portal "$work/action" | jq -c 'select(.kind == "portal")' \
  >"$work/action/fixtures/seikika.ndjson"
seikika sql --budget 0 --from "$work/capture.json" \
  "SELECT result->>'subject' AS subject FROM evidence.results
   WHERE result->>'outcome' = 'fail' ORDER BY subject" >"$work/gaps.json"
inputs=$(jq -ce 'if (.rows | length) == 1 then {service:(.rows[0].subject | ltrimstr("service:"))}
                 else error("select exactly one failing service") end' "$work/gaps.json")
preview=(seikika sql --budget 0 --portal "$work/action" --preview-action request-review
  "SELECT id AS subject FROM catalog.entities WHERE id = 'portal:platform'")
"${preview[@]}" --inputs "$inputs" | jq 'del(.confirm_token,.next)' >"$work/preview.json"
jq -e '.approval.required and .inputs.service == "orders" and
    .effects == [{"operation":"dispatch","ref":"main",
    "resource":"github:example-org/platform/actions/workflows/fleet-review.lock.yml"}]
    ' "$work/preview.json" >/dev/null
if "${preview[@]}" --inputs '{"service":"all"}' >"$work/refused.json" 2>&1; then
  echo 'self-service accepted a fleet-wide request' >&2
  exit 1
fi
jq -e '.errors | any(contains("service:") and contains("all"))' "$work/refused.json" >/dev/null
echo "Preview requires approval for orders. Fleet-wide self-service refused."
