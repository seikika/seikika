#!/usr/bin/env bats

setup() {
  repo="$BATS_TEST_DIRNAME/../.."
  checkout="$BATS_TEST_TMPDIR/checkout"
  export SEIKIKA_BIN_DIR="$checkout/target/debug"
  export SEIKIKA_CI_TOOLS="$BATS_TEST_TMPDIR/ci tools"
  export PIP_CALLS="$BATS_TEST_TMPDIR/pip-calls"
  unset GITHUB_PATH GITHUB_ENV
  mkdir -p "$checkout/scripts" "$SEIKIKA_BIN_DIR" "$SEIKIKA_CI_TOOLS/python/bin"
  cp "$repo/scripts/self-report.sh" "$checkout/scripts/"
  printf '#!/bin/sh\nexit 0\n' >"$checkout/scripts/ci-tools.sh"
  printf '#!/bin/sh\nexit 0\n' >"$SEIKIKA_BIN_DIR/seikika"
  cat >"$SEIKIKA_CI_TOOLS/python/bin/python3" <<'MOCK'
#!/bin/sh
printf '%s\n' "$*" >>"$PIP_CALLS"
case "$*" in
  *scripts/requirements-yamark.txt)
    printf '#!/bin/sh\nexit 0\n' >"${0%/*}/yamark"
    chmod +x "${0%/*}/yamark"
    ;;
esac
MOCK
  chmod +x "$SEIKIKA_BIN_DIR/seikika" "$SEIKIKA_CI_TOOLS/python/bin/python3"
}

@test "setup-only gives the maintainer the pinned formatter and its Python in the same environment" {
  run "$checkout/scripts/self-report.sh" --setup-only --print-env
  [ "$status" -eq 0 ]
  eval "$output"
  [ "$(command -v python3)" = "$SEIKIKA_CI_TOOLS/python/bin/python3" ]
  [ "$(command -v yamark)" = "$SEIKIKA_CI_TOOLS/python/bin/yamark" ]
  grep -F -- '--require-hashes --ignore-installed -r scripts/requirements-yamark.txt' "$PIP_CALLS"

  run "$checkout/scripts/self-report.sh" --setup-only --print-env
  [ "$status" -eq 0 ]
  grep -F -- '--require-hashes -r scripts/requirements-yamark.txt' "$PIP_CALLS"
}

@test "parity aborts with the actual error when the isolated Python oracle cannot import its deps" {
  python3 -m venv --without-pip "$BATS_TEST_TMPDIR/isolated"
  # Let the driver import yaml before the isolated child discards PYTHONPATH.
  touch "$BATS_TEST_TMPDIR/yaml.py"
  run env PYTHONPATH="$BATS_TEST_TMPDIR" "$BATS_TEST_TMPDIR/isolated/bin/python3" \
    "$repo/scripts/validate-parity.py" "$BATS_TEST_TMPDIR/unused-cli"
  [ "$status" -eq 2 ]
  [[ "$output" == *"Python oracle failed"* ]]
  [[ "$output" == *"No module named 'jsonschema'"* ]]
  [[ "$output" == *"--require-hashes -r"*"examples/reference-portal/tools/requirements.txt"* ]]
}
