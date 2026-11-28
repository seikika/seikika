#!/usr/bin/env bash
# Run check.py against the service-catalog acceptance fixture in a disposable container.
set -euo pipefail
repo=$(git -C "$(dirname "$0")" rev-parse --show-toplevel)
source_dir=examples/cloudflare-containers/observability
fixture_commit=4e0c66f1636d98a64f5b133e81ed13c144d0ca9b
image=grafana/otel-lgtm:0.41.2@sha256:79dbbe04d810bfe93fd0310610a1643ba4ed420e7432143a810e71e9cba2541e
work=$(mktemp -d)
container=
cleanup() {
  if [[ -n $container ]]; then docker rm -f "$container" >/dev/null; fi
  rm -rf -- "$work"
}
trap cleanup EXIT
for file in dashboard.json dashboard.yml; do
  if [[ -n ${GRAFANA_FIXTURE_DIR:-} ]]; then
    cp "$GRAFANA_FIXTURE_DIR/$file" "$work/$file"
  elif [[ -f $repo/$source_dir/$file ]]; then
    cp "$repo/$source_dir/$file" "$work/$file"
  else
    # PR #183 predates this fixture. Read the exact files from the base in git.
    git -C "$repo" show "$fixture_commit:$source_dir/$file" >"$work/$file"
  fi
  chmod 644 "$work/$file"
done
container=$(docker run -d -p 127.0.0.1::3000 \
  -e GF_AUTH_ANONYMOUS_ENABLED=true -e GF_AUTH_ANONYMOUS_ORG_ROLE=Viewer \
  -e GF_ANALYTICS_REPORTING_ENABLED=false -e GF_ANALYTICS_CHECK_FOR_UPDATES=false \
  -e GF_PLUGINS_PREINSTALL_DISABLED=true \
  --mount "type=bind,src=$work/dashboard.yml,dst=/otel-lgtm/grafana/conf/provisioning/dashboards/grafana-dashboards.yaml,readonly" \
  --mount "type=bind,src=$work/dashboard.json,dst=/otel-lgtm/seikika-runtime/dashboard.json,readonly" "$image")
url="http://$(docker port "$container" 3000/tcp)"
for _ in {1..90}; do
  if curl -fsS --max-time 2 "$url/api/dashboards/uid/seikika-runtime" >/dev/null 2>&1; then
    python3 "$repo/extensions/connectors/tests/check.py" --grafana-url "$url" "$@"
    exit 0
  fi
  sleep 1
done
docker logs --tail 30 "$container" >&2
exit 1
