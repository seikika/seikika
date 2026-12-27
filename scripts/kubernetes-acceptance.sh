#!/usr/bin/env bash
# Kubernetes acceptance (docs/design/kubernetes-workloads.md): what a component runs, from a
# cluster to its page. It validates examples/kubernetes and runs the conformance kit, then serves
# the example and checks that:
#   - each component shows the workloads its Backstage annotations select, and no others;
#   - a refresh of the component reads its workloads again;
#   - a Backstage catalog whose components carry the annotations shows them through the backstage
#     package, with no other change to the catalog, and a namespace that the portal fixes for a
#     component keeps another from copying its annotations;
#   - a workload's events, CPU and memory are read from the cluster when asked for, and a
#     container's log where the portal allows logs;
#   - without a session nothing is shown;
#   - no credential, and nothing a container was given or printed, appears in any other answer, or
#     in the server's log or state: every such value in the cluster starts with `canary-`.
# By default the cluster is the test suite's stand-in API server, which serves what a real k3s
# v1.34.1 returned (crates/seikika-connector-kubernetes/examples/mock-kubernetes.rs). To use a real
# cluster, one with a metrics server, apply examples/kubernetes/cluster/ to it and set KUBERNETES_URL, KUBERNETES_CA (the
# cluster's certificate authority, PEM or base64) and KUBERNETES_TOKEN (a token of the
# seikika/seikika-reader service account). It then also checks what that token may not do.
# Needs cargo, curl and jq. Exits 0 when every check holds; otherwise prints FAIL and the reason.
# Usage: scripts/kubernetes-acceptance.sh   (KEEP=1 keeps $WORK; SEIKIKA_BIN_DIR picks a build)
set -euo pipefail
trap 'echo "FAIL: line $LINENO exited $?" >&2' ERR
cd "$(dirname "$0")/.."
if [ -z "${SEIKIKA_BIN_DIR:-}" ]; then
  cargo build -q -p seikika-cli -p seikika-connector-git-files -p seikika-connector-kubernetes \
    -p seikika-connector-backstage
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
# Start a stand-in and print the URL it serves.
stand_in() { # name, arguments
  local name=$1
  shift
  "$PWD/target/debug/examples/$name" "$@" >"$WORK/$name.url" 2>"$WORK/$name.log" &
  PIDS+=($!)
  for _ in $(seq 50); do
    if [ -s "$WORK/$name.url" ]; then return; fi
    sleep 0.1
  done
  fail "$name did not start: $(cat "$WORK/$name.log")"
}

cargo build -q -p seikika-connector-kubernetes --example mock-kubernetes
cargo build -q -p seikika-connector-backstage --example mock-backstage
real=${KUBERNETES_URL:-}
if [ -z "$real" ]; then
  stand_in mock-kubernetes
  KUBERNETES_URL=$(cat "$WORK/mock-kubernetes.url")
  KUBERNETES_TOKEN=kubernetes-canary-token-51d0
  KUBERNETES_CA=
fi
: "${KUBERNETES_TOKEN:?KUBERNETES_TOKEN is required with KUBERNETES_URL}"
export KUBERNETES_URL KUBERNETES_CA=${KUBERNETES_CA:-}
export SEIKIKA_SECRET_KUBERNETES_TOKEN=$KUBERNETES_TOKEN
export SEIKIKA_CONNECTORS_DIR=$BIN SEIKIKA_STATE_DIR=$WORK/state

if [ -n "$real" ]; then
  echo "== what the token may not do on $KUBERNETES_URL"
  case $KUBERNETES_CA in
    *BEGIN*) printf '%s\n' "$KUBERNETES_CA" >"$WORK/ca.pem" ;;
    *) base64 -d <<<"$KUBERNETES_CA" >"$WORK/ca.pem" ;;
  esac
  printf 'header = "Authorization: Bearer %s"\n' "$KUBERNETES_TOKEN" >"$WORK/curlrc"
  status() { curl -sS -K "$WORK/curlrc" --cacert "$WORK/ca.pem" -o /dev/null -w '%{http_code}' "$@"; }
  pod=$(curl -sS -K "$WORK/curlrc" --cacert "$WORK/ca.pem" \
    "$KUBERNETES_URL/api/v1/namespaces/payments/pods" | jq -r '.items[0].metadata.name')
  [ "$(status "$KUBERNETES_URL/api/v1/pods?limit=1")" = 200 ] || fail "the token cannot list pods"
  for denied in secrets configmaps namespaces nodes namespaces/payments/secrets/payments-api \
    "namespaces/payments/pods/$pod/exec?command=id" "namespaces/payments/pods/$pod/proxy/"; do
    [ "$(status "$KUBERNETES_URL/api/v1/$denied")" = 403 ] || fail "the token may read $denied"
  done
  [ "$(status -X DELETE "$KUBERNETES_URL/api/v1/namespaces/payments/pods/$pod?dryRun=All")" = 403 ] ||
    fail "the token may delete a pod"
  rm "$WORK/curlrc"
fi

echo "== validate and conformance"
"$BIN/seikika" validate examples/kubernetes >"$WORK/validate.out" 2>&1 || fail "$(cat "$WORK/validate.out")"
config=$(jq -nc --arg url "$KUBERNETES_URL" --arg token "$KUBERNETES_TOKEN" --arg ca "$KUBERNETES_CA" \
  '{cluster: "production", url: $url, token: $token, ca: (if $ca == "" then null else $ca end)}')
"$BIN/seikika" connector test --name production --portal examples/kubernetes --config "$config" -- "$BIN/seikika-connector-kubernetes" \
  >"$WORK/conformance.out" 2>&1 || fail "$(cat "$WORK/conformance.out")"
tail -1 "$WORK/conformance.out"

# The example without its `ca` setting when the stand-in answers over plain HTTP on this machine.
mkdir "$WORK/portal"
cp -r examples/kubernetes/seikika.yaml examples/kubernetes/catalog "$WORK/portal"
[ -n "$KUBERNETES_CA" ] || sed -i.bak '/^ *ca: /d' "$WORK/portal/seikika.yaml"

serve() { # name, portal directory
  (cd "$2" && exec "$BIN/seikika" serve . --listen "127.0.0.1:0") >"$WORK/$1.log" 2>&1 &
  PIDS+=($!)
  for _ in $(seq 100); do
    URL=$(grep -oE 'http://127\.0\.0\.1:[0-9]+' "$WORK/$1.log" | head -1 || true)
    if [ -n "$URL" ] && curl -sf "$URL/readyz" >/dev/null; then return; fi
    sleep 0.1
  done
  fail "$1 did not start: $(tail -5 "$WORK/$1.log")"
}
get() { curl -sS -H 'x-seikika-user: ann' "$URL/v1/$1"; }
# Wait until a component shows these workloads, as `name:status` in order of name.
expect() { # component, output name, workloads
  local seen=
  for _ in $(seq 100); do
    get "entities/$1/workloads" >"$WORK/$2.json"
    seen=$(jq -r '[.items[]? | .name + ":" + .status] | sort | join(" ")' "$WORK/$2.json")
    if [ "$seen" = "$3" ]; then return; fi
    sleep 0.1
  done
  fail "$1 shows '$seen': $(cat "$WORK/$2.json")"
}

echo "== each component shows what its annotations select"
serve example "$WORK/portal"
payments="payments-api:healthy payments-worker:degraded settle:healthy"
expect component:payments payments "$payments"
expect component:ledger ledger "ledger-export:degraded ledger:healthy"
get entities/component:website/workloads >"$WORK/website.json"
jq -e '.selection == null and .items == []' "$WORK/website.json" >/dev/null ||
  fail "website has no annotation and shows $(cat "$WORK/website.json")"
jq -e '.items[0] | .name == "payments-worker" and .problems[0].reason == "CrashLoopBackOff"' \
  "$WORK/payments.json" >/dev/null || fail "the workload that crashes is not first"
code=$(curl -sS -o "$WORK/anonymous.json" -w '%{http_code}' "$URL/v1/entities/component:payments/workloads")
[ "$code" = 401 ] || fail "without a session: HTTP $code"

echo "== events, CPU, memory and logs are read when asked for"
live() { # component, workload, what to read and its query, output name
  local id
  id=$(jq -r --arg name "$2" '.items[] | select(.name == $name).id' "$WORK/$4.json")
  curl -sS -G -H 'x-seikika-user: ann' --data-urlencode "workload=$id" -w '\n%{http_code}' \
    "$URL/v1/entities/$1/workloads/$3" >"$WORK/live.json"
  code=$(tail -1 "$WORK/live.json")
  sed -i.bak '$d' "$WORK/live.json" && rm "$WORK/live.json.bak"
}
live component:payments payments-api activity payments
jq -e '.missing == {events: null, usage: null} and .podCount == 2
  and all(.pods[].containers[]; .memoryBytes.used > 1000000 and .memoryBytes.limit == 67108864)
  and any(.events[]; .reason == "Unhealthy" and (.message | contains("canary-probe-output")))' \
  "$WORK/live.json" >/dev/null || fail "activity of payments-api: $(cat "$WORK/live.json")"
live component:payments payments-worker activity payments
worker=$(jq -r '.pods[0].name' "$WORK/live.json")
live component:payments payments-worker "logs?pod=$worker&lines=5" payments
jq -e '.container == "worker" and (.text | contains("canary-log-line"))' "$WORK/live.json" >/dev/null ||
  fail "log of $worker: HTTP $code $(cat "$WORK/live.json")"
live component:payments payments-api "logs?pod=$worker" payments
[ "$code" = 404 ] || fail "payments-api shows the log of $worker: HTTP $code"
rm "$WORK/live.json"

echo "== a refresh reads the workloads again"
curl -sS -X POST -H 'x-seikika-user: ann' "$URL/v1/entities/component:payments/refresh" >"$WORK/refresh.json"
for command in $(jq -r '.commands[]' "$WORK/refresh.json"); do
  get "commands/$command?wait=30" >"$WORK/command-$command.json"
  jq -e '.status == "succeeded"' "$WORK/command-$command.json" >/dev/null ||
    fail "refresh: $(cat "$WORK/command-$command.json")"
done
cat "$WORK"/command-*.json | jq -se 'any(.connector == "production")' >/dev/null ||
  fail "the refresh did not read the cluster: $(cat "$WORK"/command-*.json)"
for path in "entities?kind=Workload&limit=200" "entities?kind=Component&limit=200" report \
  "search?q=payments" connectors snapshot; do
  get "$path" >"$WORK/read-$(tr -c 'a-zA-Z0-9\n' - <<<"$path").json"
done

echo "== a Backstage catalog shows them through the backstage package"
annotate='.items |= map(if .metadata.name | IN("identity-service", "design-system")
  then .metadata.annotations += {"backstage.io/kubernetes-id": "payments",
    "backstage.io/kubernetes-cluster": "production"} else . end)'
jq "$annotate" examples/backstage-federation/backstage/acme.json >"$WORK/catalog.json"
stand_in mock-backstage 0 "$WORK/catalog.json"
export BACKSTAGE_URL SEIKIKA_SECRET_BACKSTAGE_TOKEN=backstage-canary-token-5d1e7b
BACKSTAGE_URL=$(cat "$WORK/mock-backstage.url")
backstage_portal() { # directory, the package's `with`
  mkdir "$WORK/$1"
  cat >"$WORK/$1/seikika.yaml" <<YAML
apiVersion: seikika.com/v1alpha1
portal: {name: backstage-kubernetes, owner: "group:platform", seikika: "0.17"}
include: [{package: $PWD/packages/backstage, with: $2}]
connectors:
  - name: acme
    package: builtin:backstage
    runtime: in-image
    config: {deployment: acme, url: "\${env:BACKSTAGE_URL}", token: "\${secret:backstage-token}"}
    records: [backstage-api, backstage-component, backstage-domain, backstage-group,
      backstage-resource, backstage-system, backstage-user]
$(sed -n '/- name: production/,/freshness:/p' "$WORK/portal/seikika.yaml")
YAML
}
backstage_portal backstage '{}'
serve backstage "$WORK/backstage"
expect component:acme%2Fidentity-service through-backstage "$payments"
expect component:acme%2Fdesign-system copied "$payments"
# The package shows no logs unless its `workloadsLogs` says who may read them.
live component:acme%2Fidentity-service payments-api activity through-backstage
jq -e 'any(.events[]; .reason == "Unhealthy" and .withheld)' "$WORK/live.json" >/dev/null ||
  fail "a probe's output is not withheld: $(cat "$WORK/live.json")"
mv "$WORK/live.json" "$WORK/activity-without-logs.json"
live component:acme%2Fidentity-service payments-worker "logs?pod=$worker" through-backstage
[ "$code" = 403 ] || fail "logs are shown without workloadsLogs: HTTP $code"

echo "== a namespace fixed in the portal wins over the annotations"
backstage_portal pinned '{workloadsNamespaces: {component:acme/identity-service: payments}}'
serve pinned "$WORK/pinned"
expect component:acme%2Fidentity-service pinned "$payments"
get entities/component:acme%2Fdesign-system/workloads >"$WORK/unlisted.json"
jq -e '.selection == null and .items == []' "$WORK/unlisted.json" >/dev/null ||
  fail "a component the portal gives no namespace shows $(cat "$WORK/unlisted.json")"

echo "== nothing secret left the cluster"
rm "$WORK/catalog.json"
if leak=$(grep -rlE "canary-|$KUBERNETES_TOKEN" "$WORK"); then
  fail "a credential or a container's own values appear in: $leak"
fi
echo "Kubernetes acceptance: all checks passed against ${real:-the stand-in API server}"
