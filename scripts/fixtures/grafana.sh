#!/usr/bin/env bash
# Source with Bash and call start_grafana_fixture OBSERVABILITY WORK [DOCKER_ARGS]. Needs awk,
# install, Docker and curl. Returns nonzero on invalid image or failed launch.
# Start the service-catalog dashboard on an ephemeral loopback port. The caller owns
# the returned container ID and its temporary directory, including on readiness failure.
start_grafana_fixture() {
  local observability=$1 work=$2 image
  shift 2
  image=$(awk '$1 == "FROM" && $2 ~ /^grafana\/otel-lgtm:/ { print $2; exit }' "$observability/Dockerfile")
  if [[ ! $image =~ @sha256:[0-9a-f]{64}$ ]]; then
    echo "Expected a digest-pinned Grafana base image in $observability/Dockerfile" >&2
    return 1
  fi
  mkdir -p "$work/provisioning" || return 1
  install -m 644 "$observability/dashboard.yml" "$observability/dashboard.json" "$work/provisioning/" || return 1
  docker run -d -p 127.0.0.1::3000 "$@" \
    -e GF_AUTH_ANONYMOUS_ENABLED=true -e GF_AUTH_ANONYMOUS_ORG_ROLE=Viewer \
    -e GF_ANALYTICS_REPORTING_ENABLED=false -e GF_ANALYTICS_CHECK_FOR_UPDATES=false \
    -e GF_PLUGINS_PREINSTALL_DISABLED=true \
    --mount "type=bind,src=$work/provisioning/dashboard.yml,dst=/otel-lgtm/grafana/conf/provisioning/dashboards/grafana-dashboards.yaml,readonly" \
    --mount "type=bind,src=$work/provisioning/dashboard.json,dst=/otel-lgtm/seikika-runtime/dashboard.json,readonly" "$image"
}

wait_for_fixture_http() {
  local url=$1 output=${2:-/dev/null}
  for _ in {1..90}; do
    if curl -fsS --max-time 2 "$url" -o "$output" 2>/dev/null; then return 0; fi
    sleep 1
  done
  echo "Fixture did not become ready at $url" >&2
  return 1
}
