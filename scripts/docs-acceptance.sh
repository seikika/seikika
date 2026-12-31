#!/usr/bin/env bash
# Documentation acceptance (docs/design/documents.md): an existing Backstage TechDocs folder and
# OpenAPI files, read from checkouts by seikika-connector-git-files, in a portal with OpenFGA.
# It validates and tests examples/backstage-docs, checks that its fixtures are what the connector
# reads today, runs the conformance kit, then serves the checkouts with a hostile page added and
# checks in a browser that:
#   - pages, images, API operations and search results show, and links between them work;
#   - someone outside the ledger's team finds no trace of its documents; a member reads them;
#   - nothing in the hostile page or its Mermaid diagrams runs, loads or leaves the page;
#   - an entity page that is open while its catalog file changes offers the change and shows it.
# Needs bash, jq, curl, SEIKIKA_OPENFGA_BIN and Node with Playwright.
# Usage: scripts/docs-acceptance.sh          (SEIKIKA_BIN_DIR picks a build; SCREENSHOTS a folder)
#        scripts/docs-acceptance.sh --write  (only rewrite the example's fixtures)
set -euo pipefail
trap 'echo "FAIL: line $LINENO exited $?" >&2' ERR
cd "$(dirname "$0")/.."
BIN=$(cd "${SEIKIKA_BIN_DIR:-target/debug}" && pwd)
export PATH="$BIN:$PATH"
PORTAL=examples/backstage-docs
WORK=$(mktemp -d)
SERVER=
cleanup() {
  local status=$?
  if [ -n "$SERVER" ]; then
    kill "$SERVER" 2>/dev/null || true
    wait "$SERVER" 2>/dev/null || true
  fi
  if ((status != 0)) && [ -s "$WORK/server.log" ]; then tail -n 60 "$WORK/server.log" >&2; fi
  rm -rf "$WORK"
}
trap cleanup EXIT

config=$(jq -nc --arg root "$PWD/$PORTAL/repos" '{org: "acme", root: $root, splitKinds: true, documents: true}')
seikika connector drive --kinds component,api,document --config "$config" -- "$BIN/seikika-connector-git-files" |
  jq -c '{type: "record", kind, externalId, data}' >"$WORK/git-files.ndjson"
if [ "${1:-}" = --write ]; then
  cp "$WORK/git-files.ndjson" "$PORTAL/fixtures/git-files.ndjson"
  exit 0
fi

echo "1. the example's fixtures, manifest and expectations"
if ! diff "$PORTAL/fixtures/git-files.ndjson" "$WORK/git-files.ndjson" >/dev/null; then
  echo "FAIL: $PORTAL/fixtures/git-files.ndjson is not what the connector reads; run $0 --write" >&2
  exit 1
fi
seikika validate "$PORTAL"
seikika test "$PORTAL" | tail -1
ACME_REPOS=$PWD/$PORTAL/repos seikika connector test --name git-files --portal "$PORTAL" --config "$config" -- "$BIN/seikika-connector-git-files" | tail -1

echo "2. serve the checkouts, with a hostile page, behind OpenFGA"
: "${SEIKIKA_OPENFGA_BIN:?set SEIKIKA_OPENFGA_BIN to the openfga binary}"
export SEIKIKA_OPENFGA_BIN
cp -r "$PORTAL/repos" "$WORK/repos"
cp scripts/fixtures/hostile-page.md "$WORK/repos/payments/docs/hostile.md"
cp scripts/fixtures/hostile-diagrams.md "$WORK/repos/payments/docs/diagrams.md"
port=$(python3 -c 'import socket; s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])')
url=http://127.0.0.1:$port
ACME_REPOS=$WORK/repos SEIKIKA_STATE_DIR=$WORK/state SEIKIKA_AUTH_MODE=dev \
  seikika serve "$PORTAL" --fixtures --listen "127.0.0.1:$port" >"$WORK/server.log" 2>&1 &
SERVER=$!
hostile=$url/v1/entities/component:payments/docs/hostile.md
for _ in $(seq 200); do
  curl -fs -H "x-seikika-user: alice" "$hostile" >"$WORK/hostile.json" 2>/dev/null && break
  sleep 0.1
done
jq -e '.body | length > 5' "$WORK/hostile.json" >/dev/null

echo "3. a reader's browser"
node scripts/ui-docs.cjs "$url" "$WORK/repos"
echo "Documentation acceptance: all checks passed"
