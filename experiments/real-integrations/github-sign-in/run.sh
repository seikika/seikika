#!/usr/bin/env bash
# GitHub sign-in with the shipped binary: it calls https://github.com and https://api.github.com,
# and an HTTPS proxy with a certificate authority made for this run leads both to Emulate.
# Needs a built target/debug/seikika, Node with Playwright, openssl, python3 with PyYAML,
# SEIKIKA_OPENFGA_BIN and `npm --prefix scripts/github-emulate ci`.
# Usage: SEIKIKA_OPENFGA_BIN=/path/to/openfga experiments/real-integrations/github-sign-in/run.sh
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
cd "$here/../../.."
: "${SEIKIKA_OPENFGA_BIN:?set SEIKIKA_OPENFGA_BIN to the openfga binary}"
export SEIKIKA_OPENFGA_BIN
work=$(mktemp -d)
pids=()
cleanup() {
  local status=$?
  if ((status != 0)); then tail -n 30 "$work"/*.log >&2 || true; fi
  for pid in "${pids[@]}"; do kill "$pid" 2>/dev/null || true; done
  wait 2>/dev/null || true
  rm -rf "$work"
  return "$status"
}
trap cleanup EXIT
ready() {
  for _ in $(seq 300); do
    if grep -q "$2" "$1" 2>/dev/null; then return 0; fi
    sleep 0.1
  done
  echo "no \"$2\" in $1" >&2
  return 1
}
new_key=(-newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes)
openssl req -x509 "${new_key[@]}" -days 1 -subj '/CN=run authority' \
  -keyout "$work/ca.key" -out "$work/ca.pem" 2>/dev/null
openssl req "${new_key[@]}" -subj /CN=github.com -keyout "$work/key.pem" -out "$work/csr.pem" 2>/dev/null
openssl x509 -req -in "$work/csr.pem" -CA "$work/ca.pem" -CAkey "$work/ca.key" -days 1 \
  -extfile <(echo 'subjectAltName=DNS:github.com,DNS:api.github.com') -out "$work/cert.pem" 2>/dev/null
port=$(python3 -c 'import socket; s = socket.create_server(("127.0.0.1", 0)); print(s.getsockname()[1])')
portal=http://127.0.0.1:$port
node "$here/github.mjs" "$work" "$portal" >"$work/github.log" 2>&1 &
pids+=($!)
ready "$work/github.log" '"proxy"'
read -r proxy id node < <(python3 -c '
import json, sys
found = json.loads(open(sys.argv[1]).read().splitlines()[-1])
print(found["proxy"], found["id"], found["node"])' "$work/github.log")

# The reference portal, with GitHub's ids for alice in the catalog.
cp -r examples/reference-portal "$work/portal"
python3 - "$work/portal/seikika.yaml" "$id" <<'PY'
import sys
import yaml
path, number = sys.argv[1:]
manifest = yaml.safe_load(open(path))
user = next(kind for kind in manifest["kinds"] if kind["name"] == "User")
user["map"][0]["set"] = ("{'name': record.name, 'email': record.email, 'externalIds': "
                         f"record.login == 'alice' ? ['github-id:{number}'] : []}}")
yaml.safe_dump(manifest, open(path, "w"), sort_keys=False)
PY
env HTTPS_PROXY="$proxy" https_proxy="$proxy" NO_PROXY=127.0.0.1,localhost no_proxy=127.0.0.1,localhost \
  SSL_CERT_FILE="$work/ca.pem" SEIKIKA_CONNECTORS=off SEIKIKA_STATE_DIR="$work/state" \
  SEIKIKA_AUTH_MODE=github SEIKIKA_PUBLIC_URL="$portal" SEIKIKA_GITHUB_CLIENT_ID=Iv1.portal \
  SEIKIKA_GITHUB_CLIENT_SECRET=experiment-only SEIKIKA_CONNECTOR_TOKENS=idp=t-idp \
  target/debug/seikika serve "$work/portal" --listen "127.0.0.1:$port" >"$work/portal.log" 2>&1 &
pids+=($!)
ready "$work/portal.log" "serving "
curl -fsS --noproxy '*' "$portal/v1/ingest" -H 'authorization: Bearer t-idp' \
  -H 'content-type: application/x-ndjson' \
  --data-binary @examples/reference-portal/fixtures/idp.ndjson >/dev/null
sleep 2 # the portal publishes the ingested people
node "$here/browser.mjs" "$portal" "$proxy" "$work/requests.json"
if grep -qE 'experiment-only|(^|[^_])code=|gho_' "$work/portal.log"; then
  echo "MISS a secret, a code or a token reached the log" >&2
  exit 1
fi
echo "ok   no secret, code or token in the server's log"
