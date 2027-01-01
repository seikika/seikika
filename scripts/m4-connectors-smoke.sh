#!/usr/bin/env bash
# Run scripts/m4-connectors-smoke.sh with the local binaries, curl, jq and Python 3. API_PORT,
# GH_PORT and SCIM_PORT select fixture ports. Success exits 0. Other failures exit nonzero.
# End-to-end with real connectors and no fixture push: github and git-files run in-image (against a
# mock GitHub API and a local catalog checkout), the IdP arrives through the SCIM connector, the
# native tier through the API. The derived outputs must be byte-identical to the reference model's.
set -euo pipefail
cd "$(dirname "$0")/.."
source scripts/fixtures/free-ports.sh
source scripts/fixtures/write-when-ready.sh
T=${T:-target/debug}
T=$(cd "$T" && pwd)
PORTAL=${SEIKIKA_REFERENCE_PORTAL:-examples/reference-portal}
API=127.0.0.1:${API_PORT:-18086}
URL=http://$API
GH=${GH_PORT:-18997}
SCIM=127.0.0.1:${SCIM_PORT:-19100}
require_free_ports "$API" "$SCIM" "127.0.0.1:$GH"
WORK=$(mktemp -d)
PIDS=()
cleanup() {
  kill "${PIDS[@]}" 2>/dev/null || true
  wait "${PIDS[@]}" 2>/dev/null || true
  rm -rf "$WORK"
}
trap cleanup EXIT
python3 "$PORTAL/tools/mock_github.py" "$GH" &
PIDS+=($!)
python3 - "$PORTAL" "$WORK/catalog" <<'PY'
import json, os, sys
for l in open(f"{sys.argv[1]}/fixtures/git-files.ndjson"):
    if l.strip():
        d = json.loads(l)["data"]; os.makedirs(f"{sys.argv[2]}/{d['repo']}", exist_ok=True)
        json.dump(d["content"], open(f"{sys.argv[2]}/{d['repo']}/{d['path']}", "w"))
PY
export SEIKIKA_CONNECTORS_DIR="$T"
# The fixture covers GitHub, the catalog checkout and SCIM. Keep the injected
# self-description job out of this comparison regardless of what's on PATH.
SEIKIKA_CONNECTOR_CONFIG_OVERRIDES=$(
  python3 - "$GH" "$WORK/catalog" <<'PY'
import json, sys

print(json.dumps({
    "github": {"apiUrl": f"http://127.0.0.1:{sys.argv[1]}"},
    "git-files": {"root": sys.argv[2]},
    "seikika": {"jobs": []},
}))
PY
)
export SEIKIKA_CONNECTOR_CONFIG_OVERRIDES
"$T/seikika" serve "$PORTAL" --listen "$API" >"$WORK/server.log" 2>&1 &
PIDS+=($!)
for _ in $(seq 100); do
  curl -fs "$URL/readyz" >/dev/null 2>&1 && break
  sleep 0.1
done
"$T/seikika-connector-scim" --seikika "$URL" --listen "$SCIM" --connector idp --allow-unauthenticated-loopback >"$WORK/scim.log" 2>&1 &
PIDS+=($!)
for _ in $(seq 50); do
  curl -s "http://$SCIM/scim/v2/Users/x" >/dev/null 2>&1 && break
  sleep 0.1
done
python3 "$PORTAL/tools/scim_feed.py" "http://$SCIM/scim/v2"
# Wait for the in-image connectors' initial resyncs (both connectors read every declared kind).
N=0
for _ in $(seq 200); do
  if curl -fs -H x-seikika-user:dave "$URL/v1/connectors" -o "$WORK/connectors.json"; then
    N=$(
      python3 - "$WORK/connectors.json" <<'PY'
import json, sys

with open(sys.argv[1]) as response:
    connectors = json.load(response)["connectors"]
print(sum(bool(read) for connector in connectors if connector["name"] in ("github", "git-files")
          for read in connector["last_read"].values()))
PY
    )
    [ "$N" -ge 5 ] && break
  fi
  sleep 0.1
done
[ "$N" -ge 5 ] || {
  echo "GitHub and git-files did not complete their initial reads" >&2
  cat "$WORK/server.log" "$WORK/scim.log" >&2
  exit 1
}
write_when_ready -X PUT -H x-seikika-user:dave -H content-type:application/json \
  --data '{"value":"1","reason":"Runs shared CI and DNS; tier agreed in the platform review"}' \
  "$URL/v1/entities/repository:platform-infra/native/tier" >"$WORK/tier-write.json"
V=$(python3 -c 'import json,sys; print(json.load(sys.stdin)["input_version"])' <"$WORK/tier-write.json")
curl -fs -H x-seikika-user:dave "$URL/v1/ops/derived?min_snapshot=$V" >"$WORK/derived.json"
python3 - "$WORK/derived.json" "$PORTAL" <<'PY'
import json, sys
from pathlib import Path

portal = Path(sys.argv[2])
expected = {str(path.relative_to(portal)) for path in (portal / "expected").glob("*.json")}
expected.add("authz/tuples.expected.json")
d = json.loads(Path(sys.argv[1]).read_text())
files = d["files"]
if set(files) != expected:
    sys.exit(f"Unexpected derived paths: missing {sorted(expected - set(files))}, extra {sorted(set(files) - expected)}")
bad = 0
for rel, text in sorted(files.items()):
    same = (portal / rel).read_bytes() == text.encode()
    bad += not same
    print(f"  {'identical' if same else 'DIFFERENT'} {rel}")
print(f"  snapshot {d['snapshot']}")
sys.exit(1 if bad else 0)
PY
echo "connectors smoke: PASS"
