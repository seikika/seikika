#!/usr/bin/env bash
# Run check.py against the service-catalog acceptance fixture in a disposable container.
set -euo pipefail
repo=$(git -C "$(dirname "$0")" rev-parse --show-toplevel)
# shellcheck source=scripts/fixtures/grafana.sh
source "$repo/scripts/fixtures/grafana.sh"
work=$(mktemp -d)
container=
trap '
  if [[ -n $container ]]; then docker rm -f "$container" >/dev/null; fi
  rm -rf -- "$work"
' EXIT
container=$(start_grafana_fixture "$repo/examples/cloudflare-containers/observability" "$work")
url="http://$(docker port "$container" 3000/tcp)"
if ! wait_for_fixture_http "$url/api/dashboards/uid/seikika-runtime"; then
  docker logs --tail 30 "$container" >&2
  exit 1
fi
python3 "$repo/extensions/connectors/tests/check.py" --grafana-url "$url" "$@"
