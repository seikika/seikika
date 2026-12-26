#!/usr/bin/env bash
# Seikika's own portal, used as a reader would (docs/design/page-inventory.md): serves .seikika with
# this repository's real records and opens every page marked @entry in a browser, on a desktop and a
# phone. Invented catalogs passed while this one took over a minute to open a page, named an owner
# without a page and pushed two pages past a phone's edge.
# Needs curl, jq and Node with Playwright, and the binaries and embedded UI built in target/debug.
# Usage: scripts/self-portal-pages.sh          (SCREENSHOTS names a folder for pictures)
#        scripts/self-portal-pages.sh URL      (a portal that already runs)
set -euo pipefail
trap 'echo "FAIL: line $LINENO exited $?" >&2' ERR
cd "$(dirname "$0")/.."
WORK=$(mktemp -d)
SERVER=
cleanup() {
  local status=$?
  if [ -n "$SERVER" ]; then
    kill "$SERVER" 2>/dev/null || true
    wait "$SERVER" 2>/dev/null || true
  fi
  if ((status != 0)) && [ -s "$WORK/server.log" ]; then grep -v " INFO " "$WORK/server.log" | tail -n 20 | cut -c1-400 >&2 || true; fi
  rm -rf "$WORK"
}
trap cleanup EXIT

url=${1:-}
if [ -z "$url" ]; then
  port=$(python3 -c 'import socket; s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])')
  url=http://127.0.0.1:$port
  PATH="$PWD/target/debug:$PATH" SEIKIKA_SELF_PORTAL_BUILT=1 SEIKIKA_STATE_DIR="$WORK/state" \
    scripts/self-portal.sh serve --quick --listen "127.0.0.1:$port" >"$WORK/server.log" 2>&1 &
  SERVER=$!
fi

# The pages speak for the repository once every source was read, or tried.
left=
for _ in $(seq 150); do
  left=$(curl -sf -m 20 -H 'x-seikika-user: maintainer' "$url/v1/snapshot" | jq .reading || true)
  if [ "$left" = 0 ]; then break; fi
  sleep 2
done
if [ "$left" != 0 ]; then
  echo "FAIL: ${left:-all} sources were not read in five minutes" >&2
  exit 1
fi

node npm/report-ui/scripts/page-inventory.mjs | jq -c 'select(.data.entry) | .data | {id, route}' | jq -s . >"$WORK/pages.json"
node scripts/ui-self-portal.cjs "$url" "$WORK/pages.json"
echo "Seikika's own portal: all pages passed"
