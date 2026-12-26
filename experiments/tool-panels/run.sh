#!/usr/bin/env bash
# What the tool packages do against software that nobody here wrote, without an account anywhere:
#   - each request and field for PagerDuty, Sentry, Azure DevOps, Datadog and GitHub's security alerts
#     is one the vendor describes;
#   - jira.js asks Jira what the package asks, and accepts the stand-in's answer;
#   - the portal shows errors that Sentry's own SDK sent to GlitchTip, which speaks Sentry's API;
#   - dev.azure.com answers the portal's three requests about a public project.
# Needs docker, node, python3 with PyYAML, jq, curl, a built CLI with its connectors, and a network.
# Usage: experiments/tool-panels/run.sh   (KEEP=1 keeps the containers)
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../.." && pwd)
BIN=$ROOT/target/debug
WORK=$(mktemp -d)
NAME=seikika-tool-panels
PORTAL=
cleanup() {
  if [ -n "$PORTAL" ]; then kill "$PORTAL" 2>/dev/null || true; fi
  if [ -z "${KEEP:-}" ]; then
    docker rm -f "$NAME-glitchtip" "$NAME-postgres" >/dev/null 2>&1 || true
    docker network rm "$NAME" >/dev/null 2>&1 || true
    rm -rf "$WORK"
  fi
}
trap cleanup EXIT
fail() {
  echo "FAIL: $*" >&2
  exit 1
}

echo "== the vendors' descriptions"
python3 "$HERE/contracts.py" --cache "$WORK"

echo "== jira.js"
mkdir "$WORK/jira"
(cd "$WORK/jira" && npm init -y >/dev/null && npm install --silent --ignore-scripts jira.js@6.6.0 && node "$HERE/jira.mjs")

echo "== GlitchTip"
docker network create "$NAME" >/dev/null
docker run -d --name "$NAME-postgres" --network "$NAME" -e POSTGRES_HOST_AUTH_METHOD=trust postgres:16-alpine >/dev/null
sleep 5
docker run -d --name "$NAME-glitchtip" --network "$NAME" -p 127.0.0.1:8100:8000 -e PORT=8000 \
  -e DATABASE_URL="postgres://postgres@$NAME-postgres:5432/postgres" -e SECRET_KEY=local-only -e VALKEY_URL= \
  -e GLITCHTIP_DOMAIN=http://127.0.0.1:8100 glitchtip/glitchtip:latest >/dev/null
for _ in $(seq 60); do
  if curl -sf http://127.0.0.1:8100/api/0/ >/dev/null; then break; fi
  sleep 1
done
docker exec -i "$NAME-glitchtip" python manage.py shell >"$WORK/setup" 2>&1 <<'PY' || fail "$(cat "$WORK/setup")"
from django.contrib.auth import get_user_model
from apps.api_tokens.models import APIToken
from apps.organizations_ext.models import Organization
from apps.projects.models import Project, ProjectKey

user = get_user_model().objects.create_user("ann@acme.example", "local-only")
acme = Organization.objects.create(name="acme")
acme.add_user(user)
payments = Project.objects.create(name="payments", organization=acme)
key = ProjectKey.objects.filter(project=payments).first() or ProjectKey.objects.create(project=payments)
token = APIToken(user=user)
for scope in ("org:read", "project:read", "event:read"):
    setattr(token.scopes, scope, True)
token.save()
print("MADE", payments.id, key.public_key.hex, token.token)
PY
read -r _ project key SEIKIKA_SECRET_SENTRY_TOKEN < <(grep '^MADE' "$WORK/setup") || fail "$(cat "$WORK/setup")"
export SEIKIKA_SECRET_SENTRY_TOKEN
python3 -m venv "$WORK/venv"
"$WORK/venv/bin/pip" -q install --disable-pip-version-check sentry-sdk
SENTRY_AGENT_HINTS=0 "$WORK/venv/bin/python" - "http://$key@127.0.0.1:8100/$project" <<'PY'
import sys

import sentry_sdk

sentry_sdk.init(sys.argv[1])
for _ in range(3):
    try:
        raise ValueError("Refund already sent")
    except ValueError as error:
        sentry_sdk.capture_exception(error)
sentry_sdk.flush()
PY

mkdir -p "$WORK/portal/catalog/web"
cat >"$WORK/portal/seikika.yaml" <<YAML
apiVersion: seikika.com/v1alpha1
portal: {name: real-tools, title: Real tools, owner: group:default/payments, seikika: "0.18"}
include:
  - {package: $ROOT/packages/backstage, with: {techdocs: default}}
  - {package: $ROOT/packages/tools/sentry, with: {url: "http://127.0.0.1:8100", organization: acme}}
  - package: $ROOT/packages/tools/azure-devops
    with: {url: "https://dev.azure.com/dnceng-public", auth: {none: true}}
connectors:
  - name: catalog
    package: builtin:git-files
    runtime: in-image
    config: {org: acme, root: ./catalog, backstage: {deployment: default, orgFrom: [web]}}
    records: [backstage-api, backstage-component, backstage-domain, backstage-group, backstage-resource, backstage-system, backstage-user]
YAML
# GlitchTip takes a project's number, and Sentry its name or number.
cat >"$WORK/portal/catalog/web/catalog-info.yaml" <<YAML
apiVersion: backstage.io/v1alpha1
kind: Component
metadata:
  name: web
  annotations: {sentry.io/project-slug: "$project", dev.azure.com/project-repo: public/dnceng-public}
spec: {type: service, lifecycle: production, owner: payments}
---
apiVersion: backstage.io/v1alpha1
kind: Group
metadata: {name: payments}
spec: {type: team, children: []}
YAML
export SEIKIKA_CONNECTORS_DIR=$BIN SEIKIKA_STATE_DIR=$WORK/state
(cd "$WORK/portal" && exec "$BIN/seikika" serve . --listen 127.0.0.1:18081) >"$WORK/serve.log" 2>&1 &
PORTAL=$!
panel() { curl -sS -H 'x-seikika-user: ann' "http://127.0.0.1:18081/v1/entities/component:default%2Fweb/panels/$1?fresh=true"; }
for _ in $(seq 60); do
  if panel sentry 2>/dev/null | jq -e '.total == 1' >/dev/null; then break; fi
  sleep 1
done
panel sentry | jq -e '.total == 1 and (.items[0] | .title == "ValueError: Refund already sent" and .tone == "danger")' \
  >/dev/null || fail "Sentry's panel: $(panel sentry)"
echo "ok   the portal shows the error that Sentry's SDK sent"

echo "== dev.azure.com"
for name in azure-builds azure-pull-requests; do
  panel "$name" | jq -e 'all(.sources[]; .state == "read") and (.problem | not)' >/dev/null || fail "$name: $(panel "$name")"
  echo "ok   $name: $(panel "$name" | jq .total) lines"
done
