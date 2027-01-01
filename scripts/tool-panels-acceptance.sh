#!/usr/bin/env bash
# Tool panels acceptance (docs/design/tool-panels.md): what other tools know about a component, on
# its page. It validates examples/tool-panels and runs the http connector's conformance kit, then
# serves the example and checks that:
#   - each of the twelve tool packages finds the component by the annotation its Backstage plugin
#     reads, asks the tool the request the stand-in recorded, and gives lines with their status;
#   - a tool with nothing by that name says so, one at a wrong address says that, and a tool that is
#     down stops no other panel;
#   - the tech radar reads the file Backstage's plugin reads;
#   - decision records, the README and TechDocs pages show together;
#   - without a session nothing is shown;
#   - no credential appears in any answer, or in the server's log or state.
# The tools are the test suite's stand-in (crates/seikika-connector-http/tests/common/mock.rs) and
# that of the argocd connector. crates/seikika-connector-http/tests/fixtures/README.md says which
# answers were recorded from a real server.
# Needs cargo, curl and jq. Exits 0 when every check holds; otherwise prints FAIL and the reason.
# Usage: scripts/tool-panels-acceptance.sh   (KEEP=1 keeps $WORK; SEIKIKA_BIN_DIR picks a build)
set -euo pipefail
trap 'echo "FAIL: line $LINENO exited $?" >&2' ERR
cd "$(dirname "$0")/.."
if [ -z "${SEIKIKA_BIN_DIR:-}" ]; then
  cargo build -q -p seikika-cli -p seikika-connector-git-files -p seikika-connector-http \
    -p seikika-connector-argocd
fi
BIN=$(cd "${SEIKIKA_BIN_DIR:-target/debug}" && pwd)
WORK=$(mktemp -d)
PIDS=()
cleanup() {
  for pid in "${PIDS[@]}"; do kill "$pid" 2>/dev/null || true; done
  if [ -n "${KEEP:-}" ]; then echo "kept $WORK"; else rm -rf "$WORK"; fi
}
trap cleanup EXIT
fail() {
  echo "FAIL: $*" >&2
  exit 1
}
# Start a stand-in, which writes the URL it serves.
stand_in() { # name
  "$PWD/target/debug/examples/$1" >"$WORK/$1.url" 2>"$WORK/$1.log" &
  PIDS+=($!)
  for _ in $(seq 50); do
    if [ -s "$WORK/$1.url" ]; then return; fi
    sleep 0.1
  done
  fail "$1 did not start: $(cat "$WORK/$1.log")"
}

cargo build -q -p seikika-connector-http --example mock-tools
cargo build -q -p seikika-connector-argocd --example mock-argocd
stand_in mock-tools
stand_in mock-argocd
TOOLS_URL=$(cat "$WORK/mock-tools.url")
ARGOCD_URL=$(cat "$WORK/mock-argocd.url")
export ARGOCD_URL SEIKIKA_SECRET_ARGOCD_TOKEN=argocd-canary-token-7f3a9c
export SEIKIKA_SECRET_BACKSTAGE_TOKEN=backstage-canary-token
export SEIKIKA_SECRET_AZURE_DEVOPS_TOKEN=azure-canary-token \
  SEIKIKA_SECRET_DATADOG_API_KEY=datadog-api-canary-token \
  SEIKIKA_SECRET_DATADOG_APPLICATION_KEY=datadog-app-canary-token \
  SEIKIKA_SECRET_GITHUB_SECURITY_TOKEN=github-security-canary-token \
  SEIKIKA_SECRET_GITHUB_TOKEN=github-canary-token \
  SEIKIKA_SECRET_GITLAB_TOKEN=gitlab-canary-token \
  SEIKIKA_SECRET_GRAFANA_TOKEN=grafana-canary-token \
  SEIKIKA_SECRET_JENKINS_USER=portal SEIKIKA_SECRET_JENKINS_TOKEN=jenkins-canary-token \
  SEIKIKA_SECRET_JIRA_USER=portal@acme.example SEIKIKA_SECRET_JIRA_TOKEN=jira-canary-token \
  SEIKIKA_SECRET_PAGERDUTY_TOKEN=pagerduty-canary-token \
  SEIKIKA_SECRET_SENTRY_TOKEN=sentry-canary-token \
  SEIKIKA_SECRET_SONARQUBE_TOKEN=sonarqube-canary-token
export SEIKIKA_CONNECTORS_DIR=$BIN SEIKIKA_STATE_DIR=$WORK/state

echo "== validate and conformance"
mkdir "$WORK/portal"
cp -r examples/tool-panels/catalog "$WORK/portal"
sed -e "s#http://127.0.0.1:8090#$TOOLS_URL#" -e "s#\.\./\.\./packages#$PWD/packages#" \
  examples/tool-panels/seikika.yaml >"$WORK/portal/seikika.yaml"
# A second Jenkins, by including its package again.
sed -i "s#^  - package: \(.*\)/jenkins\$#  - {package: \1/jenkins, with: {url: $TOOLS_URL/jenkins, suffix: -eu, heading: \" (Europe)\", instance: eu}}\n&#
  s#url: $TOOLS_URL/jenkins}\$#url: $TOOLS_URL/jenkins, instance: default}#" "$WORK/portal/seikika.yaml"
# A second SonarQube, at an address where there is none.
sed -i "s#^  - package: \(.*\)/sonarqube\$#  - {package: \1/sonarqube, with: {url: $TOOLS_URL/elsewhere, suffix: -wrong}}\n&#" "$WORK/portal/seikika.yaml"
"$BIN/seikika" validate "$WORK/portal" >"$WORK/validate.out" 2>&1 || fail "$(cat "$WORK/validate.out")"
config=$(jq -nc --arg url "$TOOLS_URL/tech-radar" '{tool: "The tech radar", url: $url, kinds:
  {"tech-radar-entry": {get: {path: "/radar.json"}, items: "response.entries", id: "\"entry:\" + item.id"}}}')
"$BIN/seikika" connector test --name tech-radar --portal "$WORK/portal" --config "$config" -- "$BIN/seikika-connector-http" \
  >"$WORK/conformance.out" 2>&1 || fail "$(cat "$WORK/conformance.out")"
tail -1 "$WORK/conformance.out"

(cd "$WORK/portal" && exec env RUST_LOG=info "$BIN/seikika" serve . --listen 127.0.0.1:0) >"$WORK/serve.log" 2>&1 &
PIDS+=($!)
server=$!
ready=false
for _ in $(seq 600); do
  kill -0 "$server" 2>/dev/null || break
  URL=$(grep -oE 'http://127\.0\.0\.1:[0-9]+' "$WORK/serve.log" | head -1 || true)
  if [ -n "$URL" ] && curl -sf --max-time 1 "$URL/readyz" >/dev/null; then
    ready=true
    break
  fi
  sleep 0.1
done
"$ready" || fail "the portal did not become ready: $(tail -5 "$WORK/serve.log")"
get() { curl -sS -H 'x-seikika-user: ann' "$URL/v1/$1"; }
payments=entities/component:default%2Fpayments

echo "== each tool is asked about the component"
# Connectors register and the catalog is read in the first seconds.
for _ in $(seq 100); do
  get "$payments/panels" >"$WORK/panels.json"
  if [ "$(jq '.items | length' "$WORK/panels.json")" = 21 ] &&
    get "$payments/panels/argocd?fresh=true" | jq -e '.total == 1' >/dev/null &&
    get "$payments/panels/sonarqube?fresh=true" | jq -e '.total == 1' >/dev/null; then break; fi
  sleep 0.1
done
shows() { # panel, the lines' titles with their status and tone
  get "$payments/panels/$1?fresh=true" >"$WORK/panel-$1.json"
  local seen
  seen=$(jq -r 'if any(.sources[]; .state != "read") or .problem then "\(.sources) \(.problem)" else
    [.items[] | "\(.title) [\(.status) \(.tone)]"] | join("; ") end' "$WORK/panel-$1.json")
  [ "$seen" = "$2" ] || fail "$1 shows '$seen', not '$2'"
}
shows argocd "guestbook [Healthy, OutOfSync warning]"
shows azure-builds "payments-ci 20261225.2 [failed danger]; payments-ci 20261225.8 [failed danger]"
shows azure-pull-requests "!12 Refund in parts [active accent]"
shows code-scanning-alerts "Arbitrary file write during zip extraction [high danger]; Unused variable [note warning]"
shows datadog-monitors "Refund latency [Alert danger]; Card provider [No Data neutral]"
shows dependabot-alerts "Padding runs what it is given [critical danger]; Padding can loop for ever [high danger]; Padding reads one character too many [low warning]"
shows github-actions "Retry refunds [success success]; Raise the charge limit [cancelled neutral]; Log less [success success]"
shows github-pull-requests "#41 Refund in parts [open accent]; #40 Update openssl [open accent]"
shows github-releases "0.17.0 [null neutral]; 0.15.0 [null neutral]"
# The latest run of each workflow: "Log less" is an older one of the same.
shows github-default-branch "Retry refunds [success success]"
shows gitlab-pipelines "Pipeline 3248479277 [success success]; Pipeline 3248244639 [success success]"
shows gitlab-merge-requests "!8 Refund in parts [open accent]; !7 Raise the charge limit [open accent]"
shows grafana-dashboards "Payments latency [null neutral]"
shows grafana-alerts "Queue is growing [firing danger]"
shows jenkins "Build 3 [SUCCESS success]; Build 2 [FAILURE danger]; Build 1 [SUCCESS success]"
shows jira "PAY-7 Refunds arrive twice [In Progress accent]; PAY-9 Say why a card was refused [To Do neutral]"
shows pagerduty-on-call "Ann Reyes [level 1 accent]; Ben Okafor [level 2 neutral]"
shows pagerduty-incidents "#1234 Refunds are failing [triggered danger]"
shows sentry "This is an example Python exception [error danger]"
shows sonarqube "payments [gate passed success]"
echo "== SQL reads the same stored and live panel rows through the caller's session"
sql_panels=(sql --child "demo=$URL" --panel component:default/payments=jenkins --panel component:default/payments=argocd)
"$BIN/seikika" "${sql_panels[@]}" --dev-user ann 'SELECT panel,title,status FROM federation.panels' >"$WORK/sql.json"
for panel in jenkins argocd; do
  jq -e --arg panel "$panel" --slurpfile direct "$WORK/panel-$panel.json" \
    '([.rows[] | select(.panel == $panel) | {title,status}] | sort) ==
      ([$direct[0].items[] | {title,status}] | sort)' "$WORK/sql.json" >/dev/null || fail "SQL disagrees with $panel"
done
if SEIKIKA_SQL_DEMO_TOKEN=invalid "$BIN/seikika" "${sql_panels[@]}" 'SELECT count(*) FROM federation.panels' >"$WORK/denied.json" 2>&1; then
  fail "SQL exposed panel counts without a valid session"
fi
jq -e '.items[0].facts | map({(.label): .value}) | add | .Bugs == "2" and .Coverage == "0.0%"' \
  "$WORK/panel-sonarqube.json" >/dev/null || fail "measures: $(cat "$WORK/panel-sonarqube.json")"

echo "== several jobs, a label, a query and other narrower annotations"
payments=entities/component:default%2Fcheckout
shows argocd "shop [health unknown, Synced accent]"
shows azure-pipelines "payments-ci 20261225.2 [failed danger]; payments-ci 20261225.8 [failed danger]"
shows grafana-alerts "Queue is growing [firing danger]"
shows jenkins "Build 3 [SUCCESS success]; Build 2 [FAILURE danger]; Build 1 [SUCCESS success]"
shows jenkins-eu "refunds Build 2 [FAILURE danger]; docs [no build of its own neutral]; main Build 9 [SUCCESS success]"
jq -e '[.items[] | select(.name | startswith("jenkins")) | .title] == ["Jenkins builds (Europe)", "Jenkins builds"]' \
  <(get "$payments/panels") >/dev/null || fail "two servers under one heading: $(get "$payments/panels")"
shows jira "PAY-7 Refunds arrive twice [In Progress accent]"
shows jira-query "PAY-3 Refund by hand [Done neutral]; PAY-7 Refunds arrive twice [In Progress accent]"
shows sentry "This is an example Python exception [error danger]"
jq -e 'any(.items[]; .name == "azure-builds") | not' <(get "$payments/panels") >/dev/null ||
  fail "a component with its own pipelines shows all those of its repository too"
payments=entities/component:default%2Fpayments

echo "== a Jenkins job that has branches in place of builds"
get entities/component:default%2Fshop/panels/jenkins >"$WORK/branches.json"
[ "$(jq -r '[.items[] | "\(.title) [\(.status) \(.tone)]"] | join("; ")' "$WORK/branches.json")" = \
  "refunds Build 2 [FAILURE danger]; docs [no build of its own neutral]; main Build 9 [SUCCESS success]" ] ||
  fail "the branches: $(cat "$WORK/branches.json")"

get entities/component:default%2Fshop/panels/argocd >"$WORK/starting.json"
jq -e '.items[0].status == "health unknown, Synced"' "$WORK/starting.json" >/dev/null ||
  fail "an application without a health status: $(cat "$WORK/starting.json")"

echo "== the team's page gathers what the team owns"
team=entities/group:default%2Fpayments
get "$team/panels" >"$WORK/team.json"
[ "$(jq -r '[.items[] | select(.team) | .name] | sort | join(" ")' "$WORK/team.json")" = \
  "azure-pull-requests code-scanning-alerts datadog-monitors dependabot-alerts github-pull-requests gitlab-merge-requests grafana-alerts jira pagerduty-incidents sentry" ] ||
  fail "the team shows $(cat "$WORK/team.json")"
get "$team/panels/github-pull-requests" >"$WORK/team-pulls.json"
jq -e '.total == 2 and all(.items[]; .key == "acme/payments")' "$WORK/team-pulls.json" >/dev/null ||
  fail "the team's pull requests: $(cat "$WORK/team-pulls.json")"

# What is wrong comes first, however old it is.
get "$team/panels/dependabot-alerts" | jq -e '[.items[].status] == ["high", "critical", "low"]' >/dev/null ||
  fail "the team's alerts are in another order"

echo "== a component without the annotation, a name the tool does not know, and no session"
get entities/component:default%2Fweb/panels >"$WORK/web.json"
[ "$(jq -r '[.items[].name] | join(" ")' "$WORK/web.json")" = "sonarqube-wrong sonarqube" ] || fail "web shows $(cat "$WORK/web.json")"
get entities/component:default%2Fweb/panels/sonarqube >"$WORK/unknown.json"
jq -e '.items == [] and .sources[0].state == "unknown" and (.problem | contains("nothing by this name"))' \
  "$WORK/unknown.json" >/dev/null || fail "an unknown project: $(cat "$WORK/unknown.json")"
get "$payments/panels/sonarqube-wrong" >"$WORK/wrong.json"
jq -e '.sources[0].state == "failed" and (.problem | contains("does not seem to lead to SonarQube") and (contains("127.0.0.1") | not))' \
  "$WORK/wrong.json" >/dev/null || fail "a wrong address: $(cat "$WORK/wrong.json")"
code=$(curl -sS -o "$WORK/anonymous.json" -w '%{http_code}' "$URL/v1/$payments/panels/sonarqube")
[ "$code" = 401 ] || fail "without a session: HTTP $code"

echo "== the facts of Tech Insights are scored"
for component in checkout:none payments:bronze; do
  get "entities/component:default%2F${component%:*}/scorecards" >"$WORK/scorecards.json"
  jq -e --arg level "${component#*:}" '.scorecards["production-ready"].level == $level' "$WORK/scorecards.json" >/dev/null ||
    fail "${component%:*} is not at ${component#*:}: $(cat "$WORK/scorecards.json")"
done

echo "== the radar and the documents"
get "entities?kind=Technology&limit=100" >"$WORK/radar.json"
jq -e '(.items | length) == 9 and any(.items[]; .id == "technology:force-push" and .fields.ring == "HOLD"
  and .fields.ringOrder == 3 and .fields.history[0].ring == "HOLD")' "$WORK/radar.json" >/dev/null || fail "radar: $(cat "$WORK/radar.json")"
get "$payments/docs" >"$WORK/docs.json"
[ "$(jq -r '[.items[].path] | join(" ")' "$WORK/docs.json")" = "README.md index.md decisions/0001-queue-refunds.md" ] ||
  fail "documents: $(cat "$WORK/docs.json")"
jq -e '.items[2] | .status == "accepted" and .date == "2026-03-02"' "$WORK/docs.json" >/dev/null ||
  fail "whether the decision holds: $(cat "$WORK/docs.json")"

echo "== a tool that is down stops no other panel"
kill "${PIDS[0]}"
get "$payments/panels/jira?fresh=true" >"$WORK/down.json"
# An answer is kept for five seconds, so a page that asks again does not ask the tool each time.
for _ in $(seq 70); do
  if jq -e '.sources[0].state == "failed"' "$WORK/down.json" >/dev/null; then break; fi
  sleep 0.1
  get "$payments/panels/jira?fresh=true" >"$WORK/down.json"
done
jq -e '.sources[0] | .state == "failed" and (.problem | contains("Jira"))' "$WORK/down.json" >/dev/null ||
  fail "Jira is down: $(cat "$WORK/down.json")"
get "$payments/panels/argocd" | jq -e '.total == 1' >/dev/null || fail "Argo CD's panel is gone too"

echo "== no credential appears"
if leak=$(grep -rlE "canary" "$WORK"); then
  fail "a credential appears in: $leak"
fi
echo "Tool panels acceptance: all checks passed"
