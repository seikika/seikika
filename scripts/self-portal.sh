#!/usr/bin/env bash
# Seikika for Seikika (docs/design/seikika-for-seikika.md): run the portal in portal/ on this repo.
#
#   scripts/self-portal.sh serve [--listen ADDR]  live portal: API, MCP (/mcp), UI; connectors run
#                                                 in-process and re-read on refresh (default :8090)
#   scripts/self-portal.sh report [ARGS]          = seikika report .seikika ARGS: run the connectors
#                                                 once, recompute, print every scorecard with evidence
#                                                 (--skip runner: no per-crate cargo test or clippy. Line coverage still runs its own job.)
#   scripts/self-portal.sh snapshot DIR [--static] write the connectors' records to DIR/*.ndjson
#
# Agents: start `serve`, then use `seikika mcp --url http://127.0.0.1:8090 --as maintainer`
# (stdio MCP) or the CLI reads (`seikika score crate:seikika-derive --url …`).
set -euo pipefail
cd "$(dirname "$0")/.."
T=target/debug
PORTAL=.seikika

build() {
  pnpm build
  cargo build -q -p seikika-cli -p seikika-connector-runner -p seikika-meta-signals \
    -p seikika-connector-tokei -p seikika-connector-assessments -p seikika-connector-federation \
    -p seikika-maintainer-facts -p seikika-file-facts -p seikika-data-facts -p seikika-npm-facts -p seikika-cargo-facts -p seikika-workflow-facts -p seikika-betterer -p seikika-storybook -p seikika-pnpm-expo
}

# Resolve the source name through the manifest, including multiple instances of the runner.
resync() {
  "$T/seikika" connector records --name "$1" --portal "$PORTAL" >"$2"
}

snapshot() {
  local dir=$1 static=${2:-}
  mkdir -p "$dir"
  resync workspace "$dir/workspace.ndjson"
  resync workflow-inventory "$dir/workflow-inventory.ndjson"
  resync surfaces "$dir/surfaces.ndjson"
  [[ "$static" == "--static" ]] || resync runner "$dir/runner.ndjson"
}

case "${1:-report}" in
  serve)
    shift
    build
    LISTEN=127.0.0.1:8090
    [[ "${1:-}" == "--listen" ]] && LISTEN=$2
    exec env SEIKIKA_CONNECTORS_DIR="$PWD/$T" "$T/seikika" serve "$PORTAL" --listen "$LISTEN"
    ;;
  snapshot)
    build
    snapshot "${2:?usage: snapshot DIR [--static]}" "${3:-}"
    wc -l "$2"/*.ndjson
    ;;
  report)
    # `seikika report` does this natively now (F1); extra args pass through, e.g.
    # `scripts/self-portal.sh report --skip runner --baseline .seikika/results.json`.
    shift
    build
    exec env SEIKIKA_CONNECTORS_DIR="$PWD/$T" "$T/seikika" report "$PORTAL" "$@"
    ;;
  *)
    sed -n '2,12p' "$0"
    exit 2
    ;;
esac
