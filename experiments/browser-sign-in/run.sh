#!/usr/bin/env bash
# Browser sign-in end to end: Chromium, an independent OpenID provider, TLS, two replicas on one
# Postgres, and OpenFGA. Needs a built target/debug/seikika, PostgreSQL 16, Node with Playwright,
# openssl and SEIKIKA_OPENFGA_BIN.
# Usage: SEIKIKA_OPENFGA_BIN=/path/to/openfga experiments/browser-sign-in/run.sh [screenshot dir]
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
cd "$here/../.."
: "${SEIKIKA_OPENFGA_BIN:?set SEIKIKA_OPENFGA_BIN to the openfga binary}"
export SEIKIKA_OPENFGA_BIN NO_PROXY=127.0.0.1,localhost no_proxy=127.0.0.1,localhost
PGBIN=${PGBIN:-/usr/lib/postgresql/16/bin}
work=$(mktemp -d)
chmod 755 "$work"
shots=${1:-$work}
as_postgres=()
if [[ $(id -u) = 0 ]]; then
  as_postgres=(runuser -u postgres --)
  install -d -o postgres "$work/pg"
fi
pids=()
cleanup() {
  local status=$?
  if ((status != 0)); then tail -n 30 "$work"/*.log >&2 || true; fi
  for pid in "${pids[@]}"; do kill "$pid" 2>/dev/null || true; done
  wait 2>/dev/null || true
  "${as_postgres[@]}" "$PGBIN/pg_ctl" -D "$work/pg/data" -m immediate stop >/dev/null 2>&1 || true
  rm -rf "$work"
  return "$status"
}
trap cleanup EXIT
mapfile -t ports < <(python3 -c '
import socket
held = [socket.create_server(("127.0.0.1", 0)) for _ in range(5)]
print(*(s.getsockname()[1] for s in held), sep="\n")')
pg=${ports[0]} idp=${ports[1]} front=${ports[2]}
replicas=("${ports[@]:3}")
ready() {
  for _ in $(seq 300); do
    if grep -q "$2" "$1" 2>/dev/null; then return 0; fi
    sleep 0.1
  done
  echo "no \"$2\" in $1" >&2
  return 1
}

[[ -d "$here/node_modules/oidc-provider" ]] || npm ci --prefix "$here" --ignore-scripts --no-audit --no-fund >/dev/null
"${as_postgres[@]}" "$PGBIN/initdb" -A trust -U postgres -D "$work/pg/data" >/dev/null
"${as_postgres[@]}" "$PGBIN/pg_ctl" -D "$work/pg/data" -l "$work/pg/log" -w \
  -o "-p $pg -k $work/pg -c listen_addresses=127.0.0.1" start >/dev/null
openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -days 1 -subj /CN=localhost \
  -keyout "$work/key.pem" -out "$work/cert.pem" 2>/dev/null
portal=https://localhost:$front
issuer=http://127.0.0.1:$idp
node "$here/provider.mjs" "$idp" "$portal" >"$work/provider.log" 2>&1 &
pids+=($!)
node "$here/front.mjs" "$front" "$work" "${replicas[@]}" >"$work/front.log" 2>&1 &
pids+=($!)
export DATABASE_URL=postgres://postgres@127.0.0.1:$pg/postgres SEIKIKA_CONNECTORS=off
export SEIKIKA_AUTH_MODE=oidc SEIKIKA_ISSUER=$issuer SEIKIKA_PUBLIC_URL=$portal
export SEIKIKA_OIDC_CLIENT_ID=portal SEIKIKA_OIDC_CLIENT_SECRET=experiment-only
export SEIKIKA_CONNECTOR_TOKENS=idp=t-idp,github=t-github,git-files=t-git-files
for port in "${replicas[@]}"; do
  target/debug/seikika serve examples/reference-portal --listen "127.0.0.1:$port" >"$work/replica-$port.log" 2>&1 &
  pids+=($!)
  ready "$work/replica-$port.log" "serving "
done
ready "$work/provider.log" "provider ready"
ready "$work/front.log" "front ready"
for name in idp github git-files; do
  curl -fsS "http://127.0.0.1:${replicas[0]}/v1/ingest" -H "authorization: Bearer t-$name" \
    -H 'content-type: application/x-ndjson' --data-binary "@examples/reference-portal/fixtures/$name.ndjson" >/dev/null
done
sleep 3 # both replicas publish the ingested people
node "$here/browser.mjs" "$portal" "$issuer" "$shots"
# `status_code=` is an ordinary log field.
if grep -hE 'experiment-only|(^|[^_])code=' "$work"/replica-*.log; then
  echo "MISS a secret or a code reached the log" >&2
  exit 1
fi
echo "ok   no secret or code in the servers' logs"
