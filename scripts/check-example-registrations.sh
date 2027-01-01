#!/usr/bin/env bash
# From the repository root use Bash, jq and the built connectors on PATH. Supply no arguments.
# Success exits 0. Other failures exit nonzero.
# Every example portal registers its connector kinds, without the services it would read. A new
# connector, or a new record kind, needs an entry in each example that uses it.
#
#   scripts/check-example-registrations.sh    needs `seikika` on PATH and the built connectors
set -euo pipefail
cd "$(dirname "$0")/.."

# Nothing listens on port 9, and no credential is real.
export GITHUB_API_URL=http://127.0.0.1:9
export ARGOCD_URL=http://127.0.0.1:9
export ARGOCD_PUBLIC_URL=http://127.0.0.1:9
export ACME_BACKSTAGE_URL=http://127.0.0.1:9
export BACKSTAGE_URL=http://127.0.0.1:9
export BACKSTAGE_UI_URL=http://127.0.0.1:9
export GLOBEX_BACKSTAGE_URL=http://127.0.0.1:9
export INITECH_BACKSTAGE_URL=http://127.0.0.1:9
export KUBERNETES_URL=http://127.0.0.1:9
export SEIKIKA_SECRET_AZURE_DEVOPS_TOKEN=fixture
export SEIKIKA_SECRET_BACKSTAGE_TOKEN=fixture
export SEIKIKA_SECRET_DATADOG_API_KEY=fixture
export SEIKIKA_SECRET_DATADOG_APPLICATION_KEY=fixture
export SEIKIKA_SECRET_GITHUB_SECURITY_TOKEN=fixture
export SEIKIKA_SECRET_GITHUB_TOKEN=fixture
export SEIKIKA_SECRET_GITLAB_TOKEN=fixture
export SEIKIKA_SECRET_GRAFANA_TOKEN=fixture
export SEIKIKA_SECRET_JENKINS_USER=fixture
export SEIKIKA_SECRET_JENKINS_TOKEN=fixture
export SEIKIKA_SECRET_JIRA_USER=fixture
export SEIKIKA_SECRET_JIRA_TOKEN=fixture
export SEIKIKA_SECRET_PAGERDUTY_TOKEN=fixture
export SEIKIKA_SECRET_SENTRY_TOKEN=fixture
export SEIKIKA_SECRET_SONARQUBE_TOKEN=fixture
export GITLAB_URL=http://127.0.0.1:9
export GITLAB_GROUP=example
export GITLAB_TOKEN=fixture
export ACME_PORT_URL=http://127.0.0.1:9
export GLOBEX_PORT_URL=http://127.0.0.1:9
export SEIKIKA_SECRET_ACME_PORT_ID=fixture
export SEIKIKA_SECRET_ACME_PORT_SECRET=fixture
export SEIKIKA_SECRET_GLOBEX_PORT_ID=fixture
export SEIKIKA_SECRET_GLOBEX_PORT_SECRET=fixture
export SINGER_TAP="$PWD/examples/singer/tap/replay-tap.sh"
export SERVICES_CSV="$PWD/examples/singer/tap/services.csv"
export DEMO_CATALOG="$PWD/examples/demo-company/catalog"
export GITHUB_API_URL=http://127.0.0.1:9/github
export PAGERDUTY_API_URL=http://127.0.0.1:9/pagerduty
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
export PORT_JOURNAL_DIR=$work/journal
mkdir "$PORT_JOURNAL_DIR"

names=()
for manifest in examples/*/seikika.yaml; do
  case "$manifest" in
    # Secret references for connector binaries the repository does not build yet.
    examples/secret-vault-gcp/seikika.yaml) continue ;;
    # The consumer rehearsal copies the missing vendored package into a scratch portal.
    examples/standard-skill-consumer/seikika.yaml) continue ;;
  esac
  name=$(basename "$(dirname "$manifest")")
  names+=("$name")
  # Four at a time: each starts its connectors and mostly waits for them.
  while [ "$(jobs -pr | wc -l)" -ge 4 ]; do sleep 0.05; done
  {
    status=0
    seikika connector test --all --portal "$manifest" >"$work/$name.log" 2>&1 || status=$?
    echo "$status" >"$work/$name.status"
  } &
done
wait

failed=0
for name in "${names[@]}"; do
  if [ "$(cat "$work/$name.status")" = 0 ]; then
    echo "ok      examples/$name: $(tail -1 "$work/$name.log")"
  else
    echo "FAIL    examples/$name"
    sed 's/^/  /' "$work/$name.log"
    failed=1
  fi
done
# No registration may leave an entry in the Port connector's journal.
rmdir "$PORT_JOURNAL_DIR"
exit "$failed"
