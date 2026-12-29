#!/usr/bin/env bash
# Backstage acceptance (docs/design/backstage-compatibility.md): one portal over three Backstage
# deployments through seikika-connector-backstage and the backstage package. It validates
# examples/backstage-federation and runs the conformance kit, then reads the three deployments
# live with `seikika report` and checks that:
#   - the live scores equal those of the committed fixtures;
#   - the catalog is exactly the expected entities, so the aliased duplicates merged;
#   - `seikika serve` answers Backstage's Catalog API over the merged catalog through the
#     backstage surface, as the caller, and refuses writes;
#   - with one deployment down, the report fails naming it, and `--skip` reports the others;
#   - `seikika catalog draft` writes files that a portal reads with the owners CODEOWNERS names;
#   - no token appears in any output or state.
# The three deployments are always the test suite's stand-in Backstage
# (crates/seikika-connector-backstage/examples/mock-backstage.rs), serving what a real
# @backstage/plugin-catalog-backend 4.0.6 served (examples/backstage-federation/backstage/). With
# BACKSTAGE_URL and BACKSTAGE_TOKEN it also runs the conformance kit against that Backstage. With
# BACKSTAGE_NODE_PATH (the node_modules of an install with @backstage/catalog-client and
# @backstage/catalog-model) it also reads the served catalog with Backstage's own client and holds
# every entity to Backstage's validators (experiments/backstage-compat/compat-api/check.cjs).
# Needs bash 4, cargo, curl, jq and python3. Exits 0 when every check holds; otherwise prints FAIL and the reason
# and exits non-zero.
# Usage: scripts/backstage-acceptance.sh   (KEEP=1 keeps $WORK; SEIKIKA_BIN_DIR picks a build,
# which is otherwise built here)
set -euo pipefail
trap 'echo "FAIL: line $LINENO exited $?" >&2' ERR
cd "$(dirname "$0")/.."
if [ -z "${SEIKIKA_BIN_DIR:-}" ]; then
  # Portal loading injects the runner and assessments connectors alongside Backstage.
  cargo build -q -p seikika-cli -p seikika-connector-assessments -p seikika-connector-runner -p seikika-connector-git-files \
    -p seikika-facts -p seikika-connector-backstage -p seikika-surface-backstage
fi
BIN=$(cd "${SEIKIKA_BIN_DIR:-target/debug}" && pwd)
PORTAL=examples/backstage-federation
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

TOKEN=backstage-canary-token-5d1e7b # the stand-in's, crates/seikika-connector-backstage/tests/common/mock.rs
# Built each run, so a stale stand-in never answers; cargo does nothing when it is current.
cargo build -q -p seikika-facts -p seikika-connector-backstage --example mock-backstage
mock=$PWD/target/debug/examples/mock-backstage
declare -A PID
# Serve examples/backstage-federation/backstage/<deployment>.json, one stand-in per deployment.
for d in acme globex initech; do
  "$mock" 0 "$PORTAL/backstage/$d.json" >"$WORK/$d.url" 2>"$WORK/$d.log" &
  PID[$d]=$!
  PIDS+=($!)
done
for d in acme globex initech; do
  for _ in $(seq 50); do
    if [ -s "$WORK/$d.url" ]; then break; fi
    sleep 0.1
  done
  [ -s "$WORK/$d.url" ] || fail "the stand-in Backstage for $d did not start: $(cat "$WORK/$d.log")"
  export "${d^^}_BACKSTAGE_URL=$(cat "$WORK/$d.url")" "SEIKIKA_SECRET_${d^^}_BACKSTAGE_TOKEN=$TOKEN"
done
export SEIKIKA_CONNECTORS_DIR=$BIN SEIKIKA_STATE_DIR=$WORK/state

echo "== validate, test and conformance"
# Every command's console output is kept in $WORK, so the token check below reads it too.
"$BIN/seikika" validate "$PORTAL" >"$WORK/validate.out" 2>&1 || fail "validate: $(cat "$WORK/validate.out")"
"$BIN/seikika" test packages/backstage/tests >"$WORK/test.out" 2>&1 || fail "package tests: $(cat "$WORK/test.out")"
tail -1 "$WORK/test.out"
# The manifest's token is the secret set above; --config names only what differs.
config=$(jq -nc --arg url "$ACME_BACKSTAGE_URL" '{deployment: "acme", url: $url}')
"$BIN/seikika" connector test --name acme --portal "$PORTAL" --config "$config" -- "$BIN/seikika-connector-backstage" >"$WORK/conformance.out" 2>&1 ||
  fail "conformance: $(tail -5 "$WORK/conformance.out")"
tail -1 "$WORK/conformance.out"
if [ -n "${BACKSTAGE_URL:-}" ]; then
  echo "== conformance against $BACKSTAGE_URL"
  : "${BACKSTAGE_TOKEN:?BACKSTAGE_TOKEN is required with BACKSTAGE_URL}"
  # The real token goes through the environment, never argv, where ps would show it.
  config=$(jq -nc --arg url "$BACKSTAGE_URL" '{deployment: "real", url: $url}')
  SEIKIKA_SECRET_ACME_BACKSTAGE_TOKEN=$BACKSTAGE_TOKEN "$BIN/seikika" connector test --name acme --portal "$PORTAL" \
    --config "$config" -- "$BIN/seikika-connector-backstage" >"$WORK/real.out" 2>&1 ||
    fail "conformance against $BACKSTAGE_URL: $(tail -5 "$WORK/real.out")"
  tail -1 "$WORK/real.out"
fi

echo "== read three deployments live and compare with the fixtures"
"$BIN/seikika" report "$PORTAL" -o json --out "$WORK/live.json" >"$WORK/live.out" 2>&1 || fail "live report: $(tail -5 "$WORK/live.out")"
"$BIN/seikika" report "$PORTAL" --fixtures -o json --out "$WORK/fixture.json" >"$WORK/fixture.out" 2>&1 ||
  fail "fixture report: $(tail -5 "$WORK/fixture.out")"
scores() { jq -S '.scores' "$1"; }
if ! diff <(scores "$WORK/live.json") <(scores "$WORK/fixture.json"); then
  fail "the live read scores differently from $PORTAL/fixtures"
fi
# The web report's report.json holds every entity, by id.
"$BIN/seikika" report "$PORTAL" -o web --out "$WORK/live-web" >"$WORK/live-web.out" 2>&1 ||
  fail "live web report: $(tail -5 "$WORK/live-web.out")"
ids() { jq -r '.entities | keys[]' "$1/report.json" | sort; }
expected="api:acme/identity
component:acme/design-system
component:acme/identity-service
component:acme/payments
component:globex/ledger
component:globex/payments
component:initech/tps-reports
group:acme/identity
group:acme/payments
group:acme/platform
group:globex/payments
group:globex/web
group:initech/tps
system:acme/commerce
system:globex/billing
user:ada@acme.example
user:jun@acme.example
user:maria@globex.example
user:peter@initech.example"
if ! diff <(echo "$expected") <(ids "$WORK/live-web" | grep -E '^(api|component|domain|group|resource|system|user):'); then
  fail "the live catalog is not the expected entities"
fi

echo "== serve the portal and read it back through Backstage's Catalog API"
port=$(python3 -c 'import socket; s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])')
url=http://127.0.0.1:$port
"$BIN/seikika" serve "$PORTAL" --listen "127.0.0.1:$port" >"$WORK/serve.log" 2>&1 &
PIDS+=($!)
up=
for _ in $(seq 150); do
  if curl -sf -o /dev/null -H 'x-seikika-user: ada' "$url/x/backstage/api/catalog/entities?limit=1"; then
    up=1
    break
  fi
  sleep 0.2
done
[ -n "$up" ] || fail "seikika serve or its backstage surface did not start: $(tail -5 "$WORK/serve.log")"
catalog=$url/x/backstage/api/catalog
# The surface answers once its first read is done; the connectors may still be reading.
for _ in $(seq 100); do
  n=$(curl -sf -H 'x-seikika-user: ada' "$catalog/entities?fields=kind" | jq length || true)
  [ "$n" = 19 ] && break
  sleep 0.2
done
served=$(curl -sf -H 'x-seikika-user: ada' "$catalog/entities?fields=kind,metadata.name,metadata.namespace" |
  jq -r '.[] | "\(.kind | ascii_downcase):\(.metadata.namespace)/\(.metadata.name)"' | sort)
# The live catalog's entities as Backstage refs: people are in the default namespace.
want=$(echo "$expected" | sed -E 's#^user:([^@]*)@(.*)$#user:default/\1-\2#' | sort)
diff <(echo "$want") <(echo "$served") >"$WORK/served.diff" || fail "the served catalog is not the live one: $(cat "$WORK/served.diff")"
curl -sf -H 'x-seikika-user: ada' "$catalog/entities/by-name/api/acme/identity" |
  jq -e '[.relations[] | select(.type == "apiConsumedBy") | .targetRef] == ["component:initech/tps-reports"]' >/dev/null ||
  fail "api:acme/identity is not consumed by Initech's tps-reports through the surface"
status=$(curl -s -o /dev/null -w '%{http_code}' "$catalog/entities")
[ "$status" = 401 ] || fail "a caller who did not sign in read the catalog (HTTP $status)"
status=$(curl -s -o /dev/null -w '%{http_code}' -H 'x-seikika-user: ada' -H 'content-type: application/json' \
  -d '{"type":"url","target":"https://example.com/catalog-info.yaml"}' "$catalog/locations")
[ "$status" = 501 ] || fail "a write to the served catalog was not refused (HTTP $status)"
if [ -n "${BACKSTAGE_NODE_PATH:-}" ]; then
  NODE_PATH=$BACKSTAGE_NODE_PATH node -r ./experiments/backstage-compat/compat-api/sign-in.cjs \
    experiments/backstage-compat/compat-api/check.cjs "$url/x/backstage" "$WORK/claims.json" >"$WORK/claims.out" 2>&1 ||
    fail "Backstage's client or validators disagree: $(grep FAIL "$WORK/claims.out" | head -3)"
  echo "$(grep -c '^PASS' "$WORK/claims.out") claims hold with @backstage/catalog-client"
fi
echo "served $(echo "$served" | wc -l) entities at /x/backstage/api/catalog"

echo "== Globex is down: the report names it, and --skip reports the other two"
kill "${PID[globex]}"
wait "${PID[globex]}" 2>/dev/null || true
if "$BIN/seikika" report "$PORTAL" -o json --out "$WORK/outage.json" >"$WORK/outage.out" 2>&1; then
  fail "a report with a deployment down passed as if it were whole"
fi
grep -qF "Backstage globex entity list: could not connect" "$WORK/outage.out" ||
  fail "the failure does not name the deployment: $(tail -3 "$WORK/outage.out")"
"$BIN/seikika" report "$PORTAL" --skip globex -o web --out "$WORK/skip-web" >"$WORK/skip-web.out" 2>&1 ||
  fail "report with --skip globex: $(tail -5 "$WORK/skip-web.out")"
jq -e '.entities | has("component:acme/payments") and has("component:initech/tps-reports")
  and (keys | map(select(startswith("component:globex/"))) | length == 0)' \
  "$WORK/skip-web/report.json" >/dev/null || fail "--skip globex did not report Acme and Initech alone"

echo "== repositories without catalog files: seikika catalog draft writes them, and the portal reads them"
mkdir -p "$WORK/repos/web" "$WORK/repos/api" "$WORK/repos/bare"
echo '* @acme/Platform' >"$WORK/repos/web/CODEOWNERS"
echo '* @acme/web @acme/platform' >"$WORK/repos/api/CODEOWNERS"
printf 'team,email\nplatform,grace@acme.example\n' >"$WORK/teams.csv"
"$BIN/seikika" catalog draft "$WORK/repos" --members "$WORK/teams.csv" >"$WORK/draft.out" 2>&1 ||
  fail "catalog draft: $(cat "$WORK/draft.out")"
grep -qF "No file: bare (no CODEOWNERS)." "$WORK/draft.out" || fail "the draft does not name the repository without an owner"
"$BIN/seikika" init "$WORK/drafted" --name acme --from-catalog "$WORK/repos" --org-from org --owner platform \
  >"$WORK/init.out" 2>&1 || fail "init over the drafts: $(cat "$WORK/init.out")"
# The package of this checkout, so that the check needs no network.
mkdir "$WORK/drafted/packages"
cp -r packages/backstage "$WORK/drafted/packages/"
sed -i 's#github:seikika/seikika/packages/backstage@v[^}]*#./packages/backstage#' "$WORK/drafted/seikika.yaml"
"$BIN/seikika" connector records --portal "$WORK/drafted" --name catalog >"$WORK/drafted.ndjson" 2>"$WORK/drafted.err" ||
  fail "the drafts are not readable: $(tail -5 "$WORK/drafted.err")"
drafted=$(jq -r '"\(.data.ref) \([.data.relations[]? | "\(.type):\(.target.name)"] | sort | join(","))"' "$WORK/drafted.ndjson" | sort)
want="component:default/api ownedBy:web
component:default/web ownedBy:platform
group:default/platform hasMember:grace,ownerOf:web
group:default/web ownerOf:api
user:default/grace memberOf:platform"
diff <(echo "$want") <(echo "$drafted") >"$WORK/drafted.diff" || fail "the drafts do not give the expected owners and members: $(cat "$WORK/drafted.diff")"

# Reports, console output, the stand-ins' logs and the state; grep's 1 is clean, 2 is an error.
for token in "$TOKEN" ${BACKSTAGE_TOKEN:+"$BACKSTAGE_TOKEN"}; do
  rc=0
  grep -rqF -- "$token" "$WORK" || rc=$?
  case $rc in
    0) fail "a Backstage token appears in $(grep -rlF -- "$token" "$WORK" | head -3 | tr '\n' ' ')" ;;
    1) ;;
    *) fail "could not search $WORK for the token" ;;
  esac
done
echo "ok: $(echo "$expected" | wc -l) entities from three deployments; $(jq -c '[.scores["group-catalog"][] | .level] | group_by(.) | map({(.[0]): length}) | add' "$WORK/live.json")"
