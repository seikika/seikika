#!/usr/bin/env bash
# Seikika for Seikika (docs/design/seikika-for-seikika.md): run the portal in portal/ on this repo.
#
#   scripts/self-portal.sh serve [--quick] [--listen ADDR]
#                                                 live portal: API, MCP (/mcp), UI; connectors run
#                                                 in-process and re-read on refresh (default :8090)
#                                                 --quick leaves out the jobs that test, lint and
#                                                 measure coverage, to read and judge the pages
#   scripts/self-portal.sh report [ARGS]          = seikika report .seikika ARGS: run the connectors
#                                                 once, recompute, print every scorecard with evidence
#                                                 (--skip runner: no per-crate cargo test or clippy. Line coverage still runs its own job.)
#   scripts/self-portal.sh brief page:NAME [URL]  what to judge a page on, and the file to write it in.
#                                                 Needs the portal that `serve` started (at URL)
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
    -p seikika-maintainer-facts -p seikika-facts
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
  resync sdk-docs "$dir/sdk-docs.ndjson"
  [[ "$static" == "--static" ]] || resync runner "$dir/runner.ndjson"
}

case "${1:-report}" in
  serve)
    shift
    if [[ "${1:-}" == "--quick" ]]; then
      shift
      # Operations lists what these would have read as not read yet.
      export SEIKIKA_CONNECTOR_CONFIG_OVERRIDES='{"runner":{"jobs":[]},"rust-coverage":{"jobs":[]},"py-coverage":{"jobs":[]},"js-coverage":{"jobs":[]}}'
    fi
    # A caller that has just built them says so.
    [[ -n "${SEIKIKA_SELF_PORTAL_BUILT:-}" ]] || build
    LISTEN=127.0.0.1:8090
    [[ "${1:-}" == "--listen" ]] && LISTEN=$2
    exec env SEIKIKA_CONNECTORS_DIR="$PWD/$T" "$T/seikika" serve "$PORTAL" --listen "$LISTEN"
    ;;
  brief)
    # Every other connector would read, lint or test the repository, which says nothing about a page.
    # The portal under review names them all, those of its packages included.
    SKIP=$(curl -sf -H 'x-seikika-user: maintainer' "${3:-http://127.0.0.1:8090}/v1/views/ops" | jq -r \
      '[.connectors[].name | select(IN("surfaces", "seikika", "seikika-assessments", "meta-signals") | not)] | join(",")') ||
      { echo "start the portal first: scripts/self-portal.sh serve --quick" >&2 && exit 1; }
    [[ -n "${SEIKIKA_SELF_PORTAL_BUILT:-}" ]] || build
    exec env SEIKIKA_CONNECTORS_DIR="$PWD/$T" "$T/seikika" assess brief "${2:?usage: brief page:NAME [URL]}" \
      --portal "$PORTAL" --skip "$SKIP"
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
    sed -n '2,19p' "$0"
    exit 2
    ;;
esac
