#!/usr/bin/env bash
# M3 exit criteria (docs/v1-spec.md §3) on the production path: Postgres + OpenFGA as a co-process
# reading derived tuples through a view (D38). Checks: the reference .fga.yaml passes through the
# Authorizer (seikika test); A3/A4 facet shaping; A10 action authorization; PAT authentication;
# a membership removal enforced within 60 s; OpenFGA never stored a tuple.
# SQL checks require jq. Use only a disposable PGDIR. Success exits zero,
# missing prerequisites exit 2 and an assertion failure returns nonzero.
# Usage: SEIKIKA_OPENFGA_BIN=/path/to/openfga scripts/m3-acceptance.sh
# PGPORT (default: a free port the kernel picks), PGBIN and PGDIR override the Postgres defaults.
set -euo pipefail
cd "$(dirname "$0")/.."
source scripts/fixtures/free-ports.sh
PGBIN=${PGBIN:-/usr/lib/postgresql/16/bin}
export PATH="$PGBIN:$PATH"
PGDIR=${PGDIR:-/var/lib/postgresql/seikika-m3}
# A fixed port in the ephemeral range can already be taken on a shared runner (#649), so the kernel
# picks a free one unless PGPORT names it.
PORT=${PGPORT:-$(python3 -c 'import socket; s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])')}
[ -x "$PGBIN/initdb" ] || {
  echo "no initdb in $PGBIN: install PostgreSQL 16 (e.g. the PGDG apt repository) or set PGBIN" >&2
  exit 2
}
API=127.0.0.1:${API_PORT:-18081}
URL=http://$API
REPLICA_API=127.0.0.1:${REPLICA_PORT:-18082}
ROLLOUT_API=127.0.0.1:${ROLLOUT_PORT:-18083}
ROLLOUT_API_OLD=127.0.0.1:${ROLLOUT_PORT_OLD:-18084}
require_free_ports "$API" "$REPLICA_API" "$ROLLOUT_API" "$ROLLOUT_API_OLD"
RUNAS=""
[ "$(id -u)" = 0 ] && RUNAS="runuser -u postgres --"
SEIKIKA=${SEIKIKA:-target/debug/seikika}
PORTAL=examples/reference-portal
: "${SEIKIKA_OPENFGA_BIN:?set SEIKIKA_OPENFGA_BIN to the openfga binary}"
export SEIKIKA_OPENFGA_BIN
WORK=$(mktemp -d)
SERVER_PID=""
REPLICA_PID=""
ROLLOUT_PID=""
cleanup() {
  local status=$? log
  if ((status != 0)); then
    for log in "$PGDIR/pg.log" "$WORK/server.log" "$WORK/replica.log" "$WORK/rollout.log" "$WORK/renamed.log"; do
      if [[ -r "$log" ]]; then
        printf '\n--- %s ---\n' "$log" >&2
        tail -n 100 -- "$log" >&2 || true
      fi
    done
  fi
  [ -n "$ROLLOUT_PID" ] && kill "$ROLLOUT_PID" 2>/dev/null || true
  [ -n "$REPLICA_PID" ] && kill "$REPLICA_PID" 2>/dev/null || true
  [ -n "$SERVER_PID" ] && kill "$SERVER_PID" 2>/dev/null || true
  $RUNAS "$PGBIN/pg_ctl" -D "$PGDIR/data" -m fast stop >/dev/null 2>&1 || true
  rm -rf "$WORK"
  ((status == 0)) || echo "M3 acceptance: FAILED (exit $status). The failed step is above the logs." >&2
  return "$status"
}
trap cleanup EXIT
$RUNAS rm -rf "$PGDIR"
$RUNAS mkdir -p "$PGDIR"
$RUNAS "$PGBIN/initdb" -A trust -U postgres -D "$PGDIR/data" >/dev/null
$RUNAS "$PGBIN/pg_ctl" -D "$PGDIR/data" -o "-p $PORT -k $PGDIR -c listen_addresses=127.0.0.1" -l "$PGDIR/pg.log" -w start >/dev/null
export DATABASE_URL="postgres://postgres@127.0.0.1:$PORT/postgres"
export SEIKIKA_CONNECTORS=off # M3 feeds inputs through the ingest API only
as() { curl -s -H "x-seikika-user: $1" "${@:2}"; }
json() { python3 -c "import json,sys; d=json.load(sys.stdin); print($1)"; }

echo "1. seikika test (CEL expectations + .fga.yaml through the Authorizer)"
"$SEIKIKA" test "$PORTAL" | tail -2

echo "2. serve on Postgres with OpenFGA over the tuple view"
"$SEIKIKA" serve "$PORTAL" --listen "$API" >"$WORK/server.log" 2>&1 &
SERVER_PID=$!
REPLICA_URL=http://$REPLICA_API
"$SEIKIKA" serve "$PORTAL" --listen "$REPLICA_API" >"$WORK/replica.log" 2>&1 &
REPLICA_PID=$!
wait_http() {
  local url=$1
  for _ in $(seq 200); do
    curl -fs "$url" >/dev/null 2>&1 && return 0
    sleep 0.1
  done
  echo "$url never became ready" >&2
  return 1
}
wait_http "$URL/readyz"
wait_http "$REPLICA_URL/readyz"
sql() { "$PGBIN/psql" "$DATABASE_URL" -v ON_ERROR_STOP=1 -Atqc "$1"; }
[ "$(sql 'SELECT count(*) FROM public.store WHERE deleted_at IS NULL')" = 1 ]
grep -o 'authorization: [A-Za-z]*' "$WORK/server.log"
"$SEIKIKA" push "$PORTAL" --url "$URL" | tail -1
V=$(as dave "$URL/v1/snapshot" | json 'd["input_version"]')
as dave "$URL/v1/snapshot?min_snapshot=$V" >/dev/null

echo "3. A3: erin sees levels, rule details redacted"
as erin "$URL/v1/entities/repository:checkout-web/scorecards" | json '(d["scorecards"]["ownership"]["level"], d["scorecards"]["ownership"]["rules"])'
echo "4. A4: bob sees failing rules"
as bob "$URL/v1/entities/repository:checkout-web/scorecards" | json '{k: v["outcome"] for k, v in d["scorecards"]["ownership"]["rules"].items()}'
echo "  SQL retains the child policy on two replicas"
sql_children=(sql --child "east=$URL" --child "west=$REPLICA_URL" --scorecard ownership --budget 2)
sql_query="SELECT portal, subject, failing FROM federation.assessments WHERE subject='repository:checkout-web' ORDER BY portal"
# Both replicas must have published the ingested version before the comparison.
as dave -f "$REPLICA_URL/v1/snapshot?min_snapshot=$V" >/dev/null
if "$SEIKIKA" "${sql_children[@]}" --dev-user erin "$sql_query" >"$WORK/erin.json"; then
  echo "SQL treated hidden rules as complete" >&2
  exit 1
else
  [ "$?" = 1 ]
fi
jq -e '.incomplete and .http_reads == 2 and [.rows[].portal] == ["east","west"] and
  all(.rows[]; (.failing | fromjson | .redacted == true))' "$WORK/erin.json" >/dev/null
echo "5. A10: erin's preview is refused with the missing relation"
BODY='{"entity":"repository:checkout-web","inputs":{"app":"snyk-security","justification":"Need scanning before the audit"}}'
# A preview needs published permissions: until then the server answers 503 snapshot-not-ready,
# as crates/seikika-serve/tests/authz.rs's preview helper allows. Retry that, for up to 10 s.
preview() {
  local code
  for _ in $(seq 100); do
    code=$(as "$1" -o "$2" -w '%{http_code}' -X POST -H 'content-type: application/json' --data "$BODY" "$URL/v1/actions/install-approved-app/previews")
    if [ "$code" != 503 ] || ! grep -q snapshot-not-ready "$2"; then
      break
    fi
    sleep 0.1
  done
  echo "$code"
}
CODE=$(preview erin "$WORK/a10.json")
echo "  HTTP $CODE: $(json 'd["detail"]' <"$WORK/a10.json")"
[ "$CODE" = 403 ]
CODE=$(preview bob "$WORK/a10-bob.json")
echo "  bob (GitHub admin of checkout-web): HTTP $CODE"
[ "$CODE" = 200 ]

echo "6. personal access token"
TOKEN=$("$SEIKIKA" token create --user alice --label m3 2>"$WORK/token.err") || {
  cat "$WORK/token.err"
  exit 1
}
f=$(mktemp)
curl -fs -H "authorization: Bearer $TOKEN" "$URL/v1/me" -o "$f"
json '(d["user"], d["method"])' <"$f"
rm -f "$f"
CODE=$(curl -s -o /dev/null -w '%{http_code}' -H "authorization: Bearer tbx_not_a_token" "$URL/v1/me")
[ "$CODE" = 401 ] && echo "  unknown token: 401"
SEIKIKA_SQL_EAST_TOKEN="$TOKEN" SEIKIKA_SQL_WEST_TOKEN="$TOKEN" \
  "$SEIKIKA" sql --child "east=$URL" --child "west=$REPLICA_URL" --budget 2 \
  "SELECT portal, id FROM federation.entities WHERE id='repository:payments-api' ORDER BY portal" >"$WORK/token-sql.json"
jq -e '.http_reads == 2 and [.rows[].portal] == ["east","west"]' "$WORK/token-sql.json" >/dev/null
ID=$("$SEIKIKA" token list --user alice | awk -F '\t' '$3 == "m3" && $7 == "active" { print $1 }')
"$SEIKIKA" token revoke "$ID"
"$SEIKIKA" token list --user alice |
  awk -F '\t' -v id="$ID" '$1 == id && $7 == "revoked" { found = 1 } END { exit !found }'
for endpoint in "$URL" "$REPLICA_URL"; do
  CODE=$(curl -s -o /dev/null -w '%{http_code}' -H "authorization: Bearer $TOKEN" "$endpoint/v1/me")
  [ "$CODE" = 401 ] || exit 1
done
if SEIKIKA_SQL_EAST_TOKEN="$TOKEN" "$SEIKIKA" sql --child "east=$URL" \
  'SELECT count(*) FROM federation.entities' >"$WORK/revoked.json" 2>"$WORK/revoked.err"; then
  echo "SQL accepted a revoked token" >&2
  exit 1
else
  [ "$?" = 2 ]
fi
[ ! -s "$WORK/revoked.json" ]
grep -q 'HTTP 401' "$WORK/revoked.err"
if [[ $(<"$WORK/revoked.err") == *"$TOKEN"* || $(<"$WORK/token-sql.json") == *"$TOKEN"* ]]; then
  echo "SQL printed its credential" >&2
  exit 1
fi
echo "  revoked token: 401 on both replicas"

echo "7. both replicas retain a coherent snapshot through a failed permission publication"
SCORES=/v1/entities/repository:payments-api/scorecards
for endpoint in "$URL" "$REPLICA_URL"; do
  as alice "$endpoint$SCORES?min_snapshot=$V" | json 'd["scorecards"]["ownership"]["rules"]["claim-verified"]["outcome"]'
done

# A temporary constraint in the disposable database fails the snapshot write.
# PostgreSQL rolls the transaction back after it has applied its tuple changes.
sql "ALTER TABLE seikika.snapshots ADD CONSTRAINT m3_publication_gate CHECK (input_version <= $V) NOT VALID"
START=$(date +%s.%N)
NEW=$(curl -fs -X POST -H 'x-seikika-connector: idp' --data '[{"type":"record","kind":"group","externalId":"idp:group/payments","data":{"slug":"payments","displayName":"Payments","parent":"engineering","githubTeam":"acme/payments","members":[]}}]' "$URL/v1/ingest" | json 'd["input_version"]')
for _ in $(seq 100); do
  grep -q m3_publication_gate "$PGDIR/pg.log" && break
  sleep 0.1
done
grep -q m3_publication_gate "$PGDIR/pg.log"
for endpoint in "$URL" "$REPLICA_URL"; do
  code=$(as dave -o "$WORK/snapshot.json" -w '%{http_code}' "$endpoint/v1/snapshot")
  case "$code" in
    200)
      seen=$(json 'd["input_version"]' <"$WORK/snapshot.json")
      if [ "$seen" != "$V" ]; then
        echo "$endpoint published input version $seen despite failed permission publication; expected $V"
        exit 1
      fi
      ;;
    503) ;; # Refusing reads during synchronization is safe too.
    *)
      echo "unexpected snapshot response $code"
      exit 1
      ;;
  esac
done

sql "ALTER TABLE seikika.snapshots DROP CONSTRAINT m3_publication_gate"
for endpoint in "$URL" "$REPLICA_URL"; do
  # No new input follows the failure. Both replicas must recover, and responses
  # at the new watermark must already reflect the removed membership.
  as alice "$endpoint$SCORES?min_snapshot=$NEW" >"$WORK/score.json"
  [ "$(json 'd["scorecards"]["ownership"]["rules"]["redacted"]' <"$WORK/score.json")" = True ]
done
python3 -c "import time; elapsed=time.time()-$START; assert elapsed <= 60, elapsed; print(f'  enforced on both replicas after {elapsed:.2f} s (SLO 60 s)')"

echo "8. OpenFGA stored no tuples"
psql -h 127.0.0.1 -p "$PORT" -U postgres -At -c "SELECT 'view rows: ' || (SELECT count(*) FROM public.tuple) || ', OpenFGA table rows: ' || (SELECT count(*) FROM public.tuple_openfga_unused) || ', derived tuples: ' || (SELECT count(*) FROM seikika.derived_tuples)"
[ "$(psql -h 127.0.0.1 -p "$PORT" -U postgres -At -c 'SELECT count(*) FROM public.tuple_openfga_unused')" = 0 ]
echo "9. each view row's user_type is what OpenFGA's own write would store (usersets and wildcards are 'userset')"
psql -h 127.0.0.1 -p "$PORT" -U postgres -At -c "SELECT _user || ' ' || user_type FROM public.tuple WHERE _user LIKE '%*%' OR _user LIKE '%#%' ORDER BY 1 LIMIT 3"
[ "$(psql -h 127.0.0.1 -p "$PORT" -U postgres -At -c "SELECT count(*) FROM public.tuple WHERE (user_type = 'userset') <> (_user LIKE '%#%' OR _user = '*' OR _user ~ '^[^:]+:\\*$')")" = 0 ]
[ "$(psql -h 127.0.0.1 -p "$PORT" -U postgres -At -c "SELECT user_type FROM public.tuple WHERE _user = 'user:*' LIMIT 1")" = userset ]
echo "10. activate a model-only policy rollout and fence prior deployments"
old_policy=$(as dave "$URL/v1/snapshot" | json 'd["manifest_hash"]')
ROLLOUT_URL=http://$ROLLOUT_API
cp -R "$PORTAL" "$WORK/renamed"
sed -i 's/^  name: acme$/  name: renamed/' "$WORK/renamed/seikika.yaml"
store_before=$(sql 'SELECT DISTINCT store FROM public.tuple')
timeout 20 "$SEIKIKA" serve "$WORK/renamed" --listen "$ROLLOUT_API" >"$WORK/renamed.log" 2>&1 &
ROLLOUT_PID=$!
[ "$(as bob -o /dev/null -w '%{http_code}' -X POST -H 'content-type: application/json' --data "$BODY" "$URL/v1/actions/install-approved-app/previews")" = 200 ]
status=0
wait "$ROLLOUT_PID" || status=$?
ROLLOUT_PID=""
[ "$status" -eq 2 ]
grep -q "OpenFGA store is bound to portal" "$WORK/renamed.log"
[ "$(sql 'SELECT DISTINCT store FROM public.tuple')" = "$store_before" ]
[ "$(sql 'SELECT count(*) FROM public.store WHERE deleted_at IS NULL')" = 1 ]
[ "$(as dave "$URL/v1/snapshot" | json 'd["manifest_hash"]')" = "$old_policy" ]
# Simulate upgrading an existing tuple view from a release without store bindings.
sql "DELETE FROM seikika.authorization_store"
cp -R "$PORTAL" "$WORK/rollout"
sed -i 's/define can_install_apps: gh_admin or admin from portal/define can_install_apps: admin from portal/' "$WORK/rollout/authz/model.fga"
SEIKIKA_POLICY_CHANGES=approved "$SEIKIKA" serve "$WORK/rollout" --listen "$ROLLOUT_API" >"$WORK/rollout.log" 2>&1 &
ROLLOUT_PID=$!
wait_http "$ROLLOUT_URL/healthz"
[ "$(sql "SELECT store_id FROM seikika.authorization_store WHERE portal='acme'")" = "$store_before" ]
[ "$(curl -s -o /dev/null -w '%{http_code}' "$ROLLOUT_URL/readyz")" = 503 ]
[ "$(as dave "$URL/v1/snapshot" | json 'd["manifest_hash"]')" = "$old_policy" ]
kill -TERM "$ROLLOUT_PID"
wait "$ROLLOUT_PID" || true
ROLLOUT_PID=""
# Started in the background, it says so itself, long before the minute it gives a slow start.
detached() { SEIKIKA_STATE_DIR="$WORK/detached" timeout 30 "$SEIKIKA" serve "$@"; }
refused="$(SEIKIKA_POLICY_CHANGES=approved detached "$WORK/rollout" --listen "$ROLLOUT_API" --detach 2>&1)" && {
  echo "a changed policy started: $refused"
  exit 1
}
echo "nonsense: 1" >>"$WORK/rollout/seikika.yaml" # a mistake in the manifest leaves it stoppable
detached "$WORK/rollout" --stop | grep -q '^seikika: stopped'
sed -i '$d' "$WORK/rollout/seikika.yaml"
grep -q "restart with SEIKIKA_REPLACES_POLICY" <<<"$refused"
# Without that setting a policy that this database never served takes over by itself.
"$SEIKIKA" serve "$WORK/rollout" --listen "$ROLLOUT_API" >>"$WORK/rollout.log" 2>&1 &
ROLLOUT_PID=$!
wait_http "$ROLLOUT_URL/readyz"
new_policy="$(as dave "$ROLLOUT_URL/v1/snapshot" | json 'd["manifest_hash"]')"
[ "$new_policy" != "$old_policy" ]
# An instance of the replaced one that restarts does not.
refused="$(detached "$PORTAL" --listen "$ROLLOUT_API_OLD" --detach 2>&1)" && {
  echo "a replaced policy returned: $refused"
  exit 1
}
detached "$PORTAL" --stop | grep -q '^seikika: stopped'
grep -q "the database served this one before.*SEIKIKA_REPLACES_POLICY=$new_policy" <<<"$refused"
[ "$(as dave "$ROLLOUT_URL/v1/snapshot" | json 'd["manifest_hash"]')" = "$new_policy" ]
[ "$(as bob -o /dev/null -w '%{http_code}' -X POST -H 'content-type: application/json' --data "$BODY" "$ROLLOUT_URL/v1/actions/install-approved-app/previews")" = 403 ]
for endpoint in "$URL" "$REPLICA_URL"; do
  [ "$(as alice -I -o /dev/null -w '%{http_code}' "$endpoint/v1/entities")" = 503 ]
  [ "$(as alice -o /dev/null -w '%{http_code}' "$endpoint/v1/entities/commands")" = 503 ]
  [ "$(as dave -o /dev/null -w '%{http_code}' -X PUT -H 'content-type: application/json' --data '{"value":"1","reason":"fixture"}' "$endpoint/v1/entities/repository:platform-infra/native/tier")" = 503 ]
  [ "$(as bob -o /dev/null -w '%{http_code}' -X POST -H 'content-type: application/json' --data "$BODY" "$endpoint/v1/actions/install-approved-app/previews")" = 503 ]
done
[ "$(sql 'SELECT max(version) FROM seikika.input_versions')" = "$NEW" ]
echo "11. checks answered from a snapshot's tuples match OpenFGA, and no replica shows a revoked entity"
contract() { # a database of its own for each test, since each binds its own OpenFGA store
  sql "CREATE DATABASE $1"
  SEIKIKA_TEST_DATABASE_URL="postgres://postgres@127.0.0.1:$PORT/$1" \
    cargo test --locked -q -p "$2" --test "$3" -- --ignored --exact "$4"
}
contract tuple_view seikika-authz graph tuples_openfga_would_not_admit_are_read_as_it_reads_them
contract revocation seikika-api snapshot_checks no_instance_shows_a_revoked_entity_while_permissions_change
contract other_release seikika-api snapshot_checks tuples_another_release_installed_are_left_to_openfga
contract history seikika-api snapshot_checks history_counts_only_what_the_caller_may_see
contract lagging seikika-api snapshot_checks an_instance_that_lags_answers_from_no_permissions_that_were_replaced
echo "12. SIGTERM stops the server and its OpenFGA co-process"
FGA_PID=$(pgrep -P "$SERVER_PID" -f "openfga run" | head -1 || true)
if [ -z "$FGA_PID" ]; then
  echo "server $SERVER_PID has no running OpenFGA co-process"
  exit 1
fi
if ! kill -TERM "$SERVER_PID"; then
  echo "server $SERVER_PID had already exited"
  exit 1
fi
for _ in $(seq 50); do
  kill -0 "$SERVER_PID" 2>/dev/null || break
  sleep 0.1
done
for _ in $(seq 20); do
  kill -0 "$FGA_PID" 2>/dev/null || break
  sleep 0.1
done
if kill -0 "$SERVER_PID" 2>/dev/null || kill -0 "$FGA_PID" 2>/dev/null; then
  echo "still running: server $SERVER_PID or OpenFGA $FGA_PID"
  exit 1
fi
echo "  server and OpenFGA $FGA_PID exited"
SERVER_PID=""
echo "13. notifications by email and webhook from two instances, to stand-ins on this machine"
"$PGBIN/createdb" -h 127.0.0.1 -p "$PORT" -U postgres delivery_contract
python3 scripts/notification-delivery-acceptance.py "$SEIKIKA" "postgres://postgres@127.0.0.1:$PORT/delivery_contract"
echo "M3 acceptance: PASS"
