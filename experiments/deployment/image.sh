#!/usr/bin/env bash
# Build the server image from programs compiled on this machine, for a rehearsal before a release.
# It is image/Dockerfile on a base whose C library fits this machine's builds.
#
#   image.sh BIN_DIR TAG...    e.g. image.sh target/quick seikika:local seikika:next
#
# Each TAG is an image of its own. DEPLOYMENT_CA names the authority of a proxy that opens TLS.
set -euo pipefail
bin=$(cd "${1:?usage: image.sh BIN_DIR TAG...}" && pwd)
shift
root=$(cd "$(dirname "$0")/../.." && pwd)
context=$(mktemp -d)
trap 'rm -rf "$context"' EXIT
arch=$(docker version --format '{{.Server.Arch}}')
mkdir -p "$context/bin/$arch"
while read -r program; do
  install -m 0755 "$bin/$program" "$context/bin/$arch/$program"
  strip "$context/bin/$arch/$program"
done < <("$root/scripts/stage-image-archives.sh" --list "")
cp "${DEPLOYMENT_CA:-/etc/ssl/certs/ca-certificates.crt}" "$context/ca.crt"
sed -e "s#^FROM .*#FROM ${DEPLOYMENT_BASE:-ubuntu:24.04}#" \
  -e 's#^RUN set -eu; \\#COPY ca.crt /tmp/ca.crt\nRUN set -eu; export CURL_CA_BUNDLE=/tmp/ca.crt; \\#' \
  "$root/image/Dockerfile" >"$context/Dockerfile"
for tag in "$@"; do
  docker build --quiet --network host --build-arg HTTPS_PROXY --build-arg https_proxy="${HTTPS_PROXY-}" \
    --label "rehearsal=$tag" --tag "$tag" "$context" >/dev/null
  echo "$tag"
done
