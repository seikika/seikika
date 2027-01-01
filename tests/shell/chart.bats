#!/usr/bin/env bats
# Run bats tests/shell/chart.bats from the checkout root with Bash and standard Unix tools. The
# suite exercises helm, python3. Exit 0 means every case passed. Inspect the named case on
# failure.

setup() {
  # GitHub's runners have Helm. Elsewhere, also under ci-local.py, a missing Helm is a skipped test.
  if ! command -v helm >/dev/null; then
    [ -z "${GITHUB_ACTIONS:-}" ] || return 1
    skip "helm is not installed"
  fi
  chart="$BATS_TEST_DIRNAME/../../charts/seikika"
}

@test "The Helm chart renders with every option on" {
  helm lint --strict "$chart" --set existingSecret=credentials
  run helm template portal "$chart" -f - <<'VALUES'
existingSecret: credentials
portal: {files: {seikika.yaml: "a: 1", authz/model.fga: "model"}, replacesPolicy: abc}
autoscaling: {enabled: true}
networkPolicy: {enabled: true}
serviceMonitor: {enabled: true, labels: {team: platform}}
httpRoute: {enabled: true, parentRefs: [{name: gateway}], hostnames: [portal.example.com]}
ingress: {enabled: true, host: portal.example.com, tlsSecret: tls, annotations: {a: b}}
extraEnv: [{name: A, value: b}]
imagePullSecrets: [registry]
VALUES
  [ "$status" -eq 0 ]
  python3 -c '
import sys, yaml
kinds = sorted(d["kind"] for d in yaml.safe_load_all(sys.stdin) if d)
assert kinds == sorted(["ConfigMap", "Deployment", "HTTPRoute", "HorizontalPodAutoscaler", "Ingress",
    "NetworkPolicy", "Pod", "PodDisruptionBudget", "Service", "ServiceAccount", "ServiceMonitor"]), kinds
' <<<"$output"
}

@test "The Helm chart refuses values that would not do what they say" {
  run helm template portal "$chart"
  [ "$status" -ne 0 ]
  [[ "$output" == *"existingSecret is required"* ]]
  run helm template portal "$chart" --set existingSecret=credentials,replica=3
  [ "$status" -ne 0 ]
  [[ "$output" == *replica* ]]
  # A credential would end up in the release, which more people can read than the Secret.
  run helm template portal "$chart" --set existingSecret=credentials,env.DATABASE_URL=postgres://db
  [ "$status" -ne 0 ]
  [[ "$output" == *DATABASE_URL* ]]
}
