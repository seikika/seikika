#!/usr/bin/env bash
# M2 exit criteria (docs/v1-spec.md §3) against a throwaway Postgres 16:
#  1. fixtures sent through POST /v1/ingest give the same outputs as M1 (byte-identical files);
#  2. min_snapshot gives read-your-writes;
#  3. a restart loses nothing (same snapshot id, same outputs);
#  4. the publisher wrote the derived tuples to Postgres;
#  5. to 7. several instances share the database: publication, actions and connector control;
#  8. a read that leaves out nearly all of a kind removes nothing until an administrator accepts it.
# Usage: scripts/m2-acceptance.sh   (needs Cargo, Postgres 16 binaries and a built target/debug/seikika)
# PGPORT (default: a free port the kernel picks), PGBIN and PGDIR override the Postgres defaults.
set -euo pipefail
cd "$(dirname "$0")/.."
source scripts/fixtures/free-ports.sh
PGBIN=${PGBIN:-/usr/lib/postgresql/16/bin}
export PATH="$PGBIN:$PATH"
PGDIR=${PGDIR:-/var/lib/postgresql/seikika-m2}
# A fixed port in the ephemeral range can already be taken on a shared runner (#649), so the kernel
# picks a free one unless PGPORT names it.
PORT=${PGPORT:-$(python3 -c 'import socket; s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])')}
[ -x "$PGBIN/initdb" ] || {
  echo "no initdb in $PGBIN: install PostgreSQL 16 (e.g. the PGDG apt repository) or set PGBIN" >&2
  exit 2
}
API=127.0.0.1:${API_PORT:-18080}
URL=http://$API
require_free_ports "$API"
RUNAS=""
[ "$(id -u)" = 0 ] && RUNAS="runuser -u postgres --"
SEIKIKA=${SEIKIKA:-target/debug/seikika}
PORTAL=examples/reference-portal
WORK=$(mktemp -d)
SERVER_PID=""
cleanup() {
  local status=$? log
  if ((status != 0)); then
    for log in "$PGDIR/pg.log" "$WORK/server.log"; do
      if [[ -r "$log" ]]; then
        printf '\n--- %s ---\n' "$log" >&2
        tail -n 100 -- "$log" >&2 || true
      fi
    done
  fi
  [ -n "$SERVER_PID" ] && kill "$SERVER_PID" 2>/dev/null || true
  $RUNAS "$PGBIN/pg_ctl" -D "$PGDIR/data" -m fast stop >/dev/null 2>&1 || true
  rm -rf "$WORK"
  return "$status"
}
trap cleanup EXIT
$RUNAS rm -rf "$PGDIR"
$RUNAS mkdir -p "$PGDIR"
$RUNAS "$PGBIN/initdb" -A trust -U postgres -D "$PGDIR/data" >/dev/null
$RUNAS "$PGBIN/pg_ctl" -D "$PGDIR/data" -o "-p $PORT -k $PGDIR -c listen_addresses=127.0.0.1" -l "$PGDIR/pg.log" -w start >/dev/null
export DATABASE_URL="postgres://postgres@127.0.0.1:$PORT/postgres"
export SEIKIKA_CONNECTORS=off # M2 feeds inputs through the ingest API only
start() {
  "$SEIKIKA" serve "$PORTAL" --listen "$API" >>"$WORK/server.log" 2>&1 &
  SERVER_PID=$!
  for _ in $(seq 100); do
    curl -fs "$URL/readyz" >/dev/null 2>&1 && return
    sleep 0.1
  done
  cat "$WORK/server.log"
  exit 1
}
compare() { # compare the server's reference-format export with the committed files
  curl -fs -H x-seikika-user:dave "$URL/v1/ops/derived?min_snapshot=$1" >"$WORK/derived.json"
  python3 - "$WORK/derived.json" "$PORTAL" <<'PY'
import json, sys
d = json.load(open(sys.argv[1])); bad = 0
for rel, text in sorted(d["files"].items()):
    same = open(f"{sys.argv[2]}/{rel}").read() == text
    bad += not same
    print(f"  {'identical' if same else 'DIFFERENT'} {rel}")
print(f"  snapshot {d['snapshot']}")
sys.exit(1 if bad else 0)
PY
}
echo "1. fixtures through the ingest API"
start
"$SEIKIKA" push "$PORTAL" --url "$URL" | tail -1
V=$(
  f=$(mktemp)
  curl -fs -H x-seikika-user:dave "$URL/v1/snapshot" -o "$f"
  python3 -c 'import json,sys; print(json.load(sys.stdin)["input_version"])' <"$f"
  rm -f "$f"
)
compare "$V"
SNAP1=$(
  f=$(mktemp)
  curl -fs -H x-seikika-user:dave "$URL/v1/snapshot" -o "$f"
  python3 -c 'import json,sys; print(json.load(sys.stdin)["snapshot"])' <"$f"
  rm -f "$f"
)

echo "2. read-your-writes"
# user:erin has a single source (the IdP), so deleting its record removes the entity.
REC=$(grep '"login":"erin"' "$PORTAL/fixtures/idp.ndjson")
DEL=$(python3 -c 'import json,sys; r=json.loads(sys.argv[1]); print(json.dumps({"type":"delete","kind":r["kind"],"externalId":r["externalId"]}))' "$REC")
N=$(
  f=$(mktemp)
  curl -fs -H x-seikika-user:dave -X POST "$URL/v1/ingest" -H 'x-seikika-connector: idp' --data-binary "$DEL" -o "$f"
  python3 -c 'import json,sys; print(json.load(sys.stdin)["input_version"])' <"$f"
  rm -f "$f"
)
CODE=$(curl -s -H x-seikika-user:dave -o /dev/null -w '%{http_code}' "$URL/v1/entities/user:erin?min_snapshot=$N")
[ "$CODE" = 404 ] && echo "  deleted user:erin is gone at min_snapshot=$N" || {
  echo "  expected 404, got $CODE"
  exit 1
}
N=$(
  f=$(mktemp)
  curl -fs -H x-seikika-user:dave -X POST "$URL/v1/ingest" -H 'x-seikika-connector: idp' --data-binary "$REC" -o "$f"
  python3 -c 'import json,sys; print(json.load(sys.stdin)["input_version"])' <"$f"
  rm -f "$f"
)
f=$(mktemp)
curl -fs -H x-seikika-user:dave "$URL/v1/entities/user:erin?min_snapshot=$N" -o "$f"
python3 -c 'import json,sys; e=json.load(sys.stdin); assert e["fields"]["name"]=="Erin Park"; print("  restored user:erin visible at min_snapshot='"$N"'")' <"$f"
rm -f "$f"
compare "$N" >/dev/null && echo "  outputs identical again after delete + restore"
SNAP2=$(
  f=$(mktemp)
  curl -fs -H x-seikika-user:dave "$URL/v1/snapshot" -o "$f"
  python3 -c 'import json,sys; print(json.load(sys.stdin)["snapshot"])' <"$f"
  rm -f "$f"
)

echo "3. restart"
kill "$SERVER_PID"
wait "$SERVER_PID" 2>/dev/null || true
SERVER_PID=""
start
SNAP3=$(
  f=$(mktemp)
  curl -fs -H x-seikika-user:dave "$URL/v1/snapshot" -o "$f"
  python3 -c 'import json,sys; print(json.load(sys.stdin)["snapshot"])' <"$f"
  rm -f "$f"
)
[ "$SNAP3" = "$SNAP2" ] && echo "  same snapshot after restart: $SNAP3" || {
  echo "  snapshot changed: $SNAP2 → $SNAP3"
  exit 1
}
compare "${SNAP3%%.*}"

echo "4. derived tuples in Postgres"
COUNT=$(psql -h 127.0.0.1 -p "$PORT" -U postgres -At -c "SELECT count(*) FROM seikika.derived_tuples")
WANT=$(python3 -c 'import json; print(len(json.load(open("'"$PORTAL"'/authz/tuples.expected.json"))))')
[ "$COUNT" = "$WANT" ] && echo "  $COUNT tuples published (expected $WANT)" || {
  echo "  $COUNT tuples, expected $WANT"
  exit 1
}
SNAPS=$(psql -h 127.0.0.1 -p "$PORT" -U postgres -At -c "SELECT count(*) FROM seikika.snapshots")
echo "  $SNAPS snapshots recorded (first: $SNAP1)"
echo "4b. the audit log outlives a restart and is copied from a place (seikika audit)"
curl -fs -o /dev/null -X PUT -H x-seikika-user:dave -H 'content-type: application/json' \
  "$URL/v1/entities/repository:payments-api/native/tier" -d '{"value":"1"}'
"$SEIKIKA" audit --url "$URL" --as user:dave --after 0 --limit 1 -o json >"$WORK/audit.ndjson"
python3 - "$WORK/audit.ndjson" <<'PY'
import json, sys
events = [json.loads(line) for line in open(sys.argv[1])]
places = [e["seq"] for e in events]
assert places == sorted(set(places)), places
assert events[0]["event"] in ("policy.change", "access.change"), events[0]
assert any(e["event"] == "field.write" and e["actor"]["user"] == "user:dave" for e in events), events
print(f"  {len(events)} events, from the first start to a change just now")
PY
echo "5. concurrent writer and publisher contracts, and schema contracts, in an isolated database"
"$PGBIN/createdb" -h 127.0.0.1 -p "$PORT" -U postgres publication_contract
SEIKIKA_TEST_DATABASE_URL="postgres://postgres@127.0.0.1:$PORT/publication_contract" \
  cargo test --locked -p seikika-store --test publication -- --ignored --test-threads=1
SEIKIKA_TEST_DATABASE_URL="postgres://postgres@127.0.0.1:$PORT/publication_contract" \
  cargo test --locked -p seikika-store --test served_policies -- --ignored
SEIKIKA_TEST_DATABASE_URL="postgres://postgres@127.0.0.1:$PORT/publication_contract" \
  cargo test --locked -p seikika-store --test schema_contract_pg -- --ignored --test-threads=1
SEIKIKA_TEST_DATABASE_URL="postgres://postgres@127.0.0.1:$PORT/publication_contract" \
  cargo test --locked -p seikika-store --test notifications -- --ignored --test-threads=1
SEIKIKA_TEST_DATABASE_URL="postgres://postgres@127.0.0.1:$PORT/publication_contract" \
  cargo test --locked -p seikika-store --test history -- --ignored
SEIKIKA_TEST_DATABASE_URL="postgres://postgres@127.0.0.1:$PORT/publication_contract" \
  cargo test --locked -p seikika-store --test audit -- --ignored
"$PGBIN/createdb" -h 127.0.0.1 -p "$PORT" -U postgres audit_contract
SEIKIKA_TEST_DATABASE_URL="postgres://postgres@127.0.0.1:$PORT/audit_contract" \
  cargo test --locked -p seikika-api --lib audit::tests -- --ignored
"$PGBIN/createdb" -h 127.0.0.1 -p "$PORT" -U postgres control_contract
SEIKIKA_TEST_DATABASE_URL="postgres://postgres@127.0.0.1:$PORT/control_contract" \
  cargo test --locked -p seikika-store --test control_pg -- --ignored --test-threads=1
SEIKIKA_TEST_DATABASE_URL="postgres://postgres@127.0.0.1:$PORT/control_contract" \
  cargo test --locked -p seikika-api --lib control::tests -- --ignored --test-threads=1
"$PGBIN/createdb" -h 127.0.0.1 -p "$PORT" -U postgres snapshot_contract
SEIKIKA_TEST_DATABASE_URL="postgres://postgres@127.0.0.1:$PORT/snapshot_contract" \
  cargo test --locked -p seikika-api --lib state::tests -- --ignored --test-threads=1
"$PGBIN/createdb" -h 127.0.0.1 -p "$PORT" -U postgres server_contract
SEIKIKA_TEST_DATABASE_URL="postgres://postgres@127.0.0.1:$PORT/server_contract" \
  cargo test --locked -p seikika-serve --lib server::database_tests -- --ignored --test-threads=1
echo "6. durable action admission and recovery across two replicas"
"$PGBIN/createdb" -h 127.0.0.1 -p "$PORT" -U postgres action_contract
PATH="$PGBIN:$PATH" python3 scripts/action-durability-acceptance.py "$SEIKIKA" "postgres://postgres@127.0.0.1:$PORT/action_contract"
echo "7. connector control shared by three instances that are killed, frozen and rolled"
"$PGBIN/createdb" -h 127.0.0.1 -p "$PORT" -U postgres connector_control
python3 scripts/connector-ha-acceptance.py "$SEIKIKA" "postgres://postgres@127.0.0.1:$PORT/connector_control"
echo "8. a large removal waits for an administrator (seikika connector resync)"
# The example that reads Backstage catalog files, in memory, with a file of 60 more components.
mkdir -p "$WORK/copy/examples"
cp -r packages "$WORK/copy/"
cp -r examples/backstage-files "$WORK/copy/examples/"
FILES=$WORK/copy/examples/backstage-files
mkdir "$FILES/repos/batch"
batch() { # write a catalog file with this many components
  for i in $(seq "$1"); do
    printf -- '---\napiVersion: backstage.io/v1alpha1\nkind: Component\nmetadata: {name: batch-%s}\n' "$i"
    printf 'spec: {type: service, lifecycle: production, owner: platform}\n'
  done >"$FILES/repos/batch/catalog-info.yaml"
}
resync() { # resync EXIT_CODE TEXT USER [ARGS]: the command's exit code, and a line it must print
  local want=$1 text=$2 user=$3 code=0
  shift 3
  "$SEIKIKA" connector resync catalog --kind backstage-component --url "$URL" --as "$user" "$@" \
    >"$WORK/resync.txt" 2>&1 || code=$?
  if [ "$code" != "$want" ] || ! grep -qF -- "$text" "$WORK/resync.txt"; then
    echo "resync as $user $*: exit code $code, wanted $want and: $text" >&2
    cat "$WORK/resync.txt" >&2
    exit 1
  fi
}
verify() { # verify EXIT_CODE TEXT ARGS: the command's exit code, and a line it must print
  local want=$1 text=$2 code=0
  shift 2
  "$SEIKIKA" verify "$FILES" --url "$URL" "$@" >"$WORK/verify.txt" 2>&1 || code=$?
  if [ "$code" != "$want" ] || ! grep -qF -- "$text" "$WORK/verify.txt"; then
    echo "verify $*: exit code $code, wanted $want and: $text" >&2
    cat "$WORK/verify.txt" >&2
    exit 1
  fi
}
components() {
  "$SEIKIKA" query --kind Component --url "$URL" --as grace@acme.example -o json |
    grep -o '"component:default/batch-[0-9]*"' | sort -u | wc -l
}
batch 60
kill "$SERVER_PID"
wait "$SERVER_PID" 2>/dev/null || true
PROGRAM=$(realpath "$SEIKIKA")
( # its catalog files are at ./repos
  unset DATABASE_URL SEIKIKA_CONNECTORS
  cd "$FILES" && exec "$PROGRAM" serve . --listen "$API"
) >>"$WORK/server.log" 2>&1 &
SERVER_PID=$!
ADMIN=grace@acme.example
# Until the first reads are in, and with them who is an administrator.
for _ in $(seq 100); do
  "$SEIKIKA" connector resync catalog --kind backstage-component --url "$URL" --as "$ADMIN" >/dev/null 2>&1 && break
  sleep 0.2
done
resync 0 succeeded "$ADMIN"
[ "$(components)" = 60 ] || {
  echo "the portal should hold 60 components, not $(components)" >&2
  exit 1
}
if [ -n "${SEIKIKA_OPENFGA_BIN:-}" ]; then
  verify 0 "runs this manifest and access model" --as "$ADMIN"
  verify 1 "not an administrator's" --as ada@acme.example --timeout 0
fi
batch 1
# Without OpenFGA, every caller of a development server is an administrator.
[ -z "${SEIKIKA_OPENFGA_BIN:-}" ] || resync 2 "not a portal admin" ada@acme.example --accept-removals 59
# The manifest is the running one, so a plan over the stored records finds nothing.
"$SEIKIKA" plan "$FILES" --remote "$URL" --as "$ADMIN" >"$WORK/plan.txt"
grep -qF "Compared over the records of $URL" "$WORK/plan.txt"
grep -qx "No changes." "$WORK/plan.txt"
resync 1 "--accept-removals 59" "$ADMIN"
[ -z "${SEIKIKA_OPENFGA_BIN:-}" ] || verify 1 "catalog no longer reports 59 backstage-component" --as "$ADMIN" --timeout 0
resync 1 "kept 59 of" "$ADMIN" --accept-removals 58
[ "$(components)" = 60 ] || {
  echo "a held removal took components: $(components) of 60 left" >&2
  exit 1
}
resync 0 succeeded "$ADMIN" --accept-removals 59
[ "$(components)" = 1 ] || {
  echo "an accepted removal should leave 1 component, not $(components)" >&2
  exit 1
}
echo "  59 of 60 kept, refused to a reader and for 58, removed for 59"
echo "M2 acceptance: PASS"
