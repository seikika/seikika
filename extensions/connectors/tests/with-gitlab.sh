#!/usr/bin/env bash
# Exercise the Python replacement and the Rust connector against the repository's local GitLab CE.
set -euo pipefail
repo=$(git -C "$(dirname "$0")" rev-parse --show-toplevel)
bin=${SEIKIKA_BIN_DIR:-$repo/target/debug}
work=$(mktemp -d)
export GITLAB_NAME="seikika-sdk-${work##*.}" GITLAB_HARNESS_DIR="$work/harness"
export GITLAB_PORT
GITLAB_PORT=$(python3 -c 'import socket; s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])')
# The harness creates a token only inside this disposable instance.
unset GITLAB_ROOT_TOKEN GITLAB_TOKEN
cleanup() {
  "$repo/scripts/gitlab/harness.sh" down
  rm -rf -- "$work"
}
trap cleanup EXIT
# The shell executor runs as gitlab-runner inside the container.
install -d -m 755 "$work/bin"
if [[ ${1:-} == --federation ]]; then
  # Child portals are the federation connector's; every portal declares the assessments connector.
  install -m 755 "$bin/seikika-file-facts" "$work/bin/"
  for connector in runner federation assessments; do
    install -m 755 "$bin/seikika-connector-$connector" "$work/bin/"
  done
fi
install -m 755 "$bin/seikika" "$work/bin/seikika"
install -m 644 "$repo/extensions/connectors/python/"{gitlab,seikika_connector}.py "$work/bin/"
cat >"$work/bin/seikika-connector-gitlab" <<'LAUNCH'
#!/bin/sh
exec python3 "$(dirname "$0")/gitlab.py"
LAUNCH
chmod 755 "$work/bin/seikika-connector-gitlab"
export SEIKIKA_BIN_DIR="$work/bin"
env_file=$("$repo/scripts/gitlab/harness.sh" up)
python3 "$repo/extensions/connectors/tests/gitlab_parity.py" "$env_file" "$bin"
if [[ ${1:-} == --federation ]]; then
  "$repo/scripts/gitlab-acceptance.sh"
fi
