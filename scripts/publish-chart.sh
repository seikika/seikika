#!/usr/bin/env bash
# Run scripts/publish-chart.sh VERSION REGISTRY/PATH with Helm and registry credentials. This
# pushes a release. Success exits 0. Other failures exit nonzero.
# Package the Helm chart as one release and push it to an OCI registry that Docker is signed in to.
#   publish-chart.sh VERSION REGISTRY/PATH    e.g. publish-chart.sh 0.21.0 ghcr.io/seikika/charts
# Prints `name=` and `digest=` of what it pushed, for a workflow's outputs. A registry on this
# machine is used without TLS.
set -euo pipefail
version=${1:?usage: publish-chart.sh VERSION REGISTRY/PATH}
registry=${2:?usage: publish-chart.sh VERSION REGISTRY/PATH}
chart=$(cd "$(dirname "$0")/../charts/seikika" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
plain=()
[[ $registry == localhost:* || $registry == 127.0.0.1:* ]] && plain=(--plain-http)
helm package "$chart" --version "$version" --app-version "$version" --destination "$work" >&2
pushed=$(helm push "$work/seikika-$version.tgz" "oci://$registry" "${plain[@]}" 2>&1) || {
  echo "$pushed" >&2
  exit 1
}
echo "$pushed" >&2
digest=$(sed -n 's/^Digest: //p' <<<"$pushed")
[[ $digest =~ ^sha256:[0-9a-f]{64}$ ]] || {
  echo "helm push printed no digest" >&2
  exit 1
}
echo "name=$registry/seikika"
echo "digest=$digest"
