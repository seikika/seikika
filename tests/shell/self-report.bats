#!/usr/bin/env bats
# Run bats tests/shell/self-report.bats from the checkout root with Bash and standard Unix
# tools. The suite exercises cargo, curl, git, python3, sha256sum, tar, zip. Exit 0 means every
# case passed. Inspect the named case on failure.

bats_require_minimum_version 1.5.0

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

@test "a failed download still gives the shell the other tools, and exits 1" {
  printf '#!/bin/sh\necho "ci-tools: not installed: gofmt" >&2\nexit 1\n' >"$checkout/scripts/ci-tools.sh"
  run --separate-stderr "$checkout/scripts/self-report.sh" --setup-only --print-env
  [ "$status" -eq 1 ]
  [[ "$stderr" == *'not installed: gofmt'*'the setup is incomplete'*'pinned tools'*'eval "$setup"'* ]]
  eval "$output"
  [ "$(command -v yamark)" = "$SEIKIKA_CI_TOOLS/python/bin/yamark" ]
  [ "$(command -v seikika)" = "$SEIKIKA_BIN_DIR/seikika" ]
}

@test "a failed Python environment still gives the shell the tools, but not later Actions steps" {
  rm -r "$SEIKIKA_CI_TOOLS/python"
  mkdir "$BATS_TEST_TMPDIR/stubs"
  printf '#!/bin/sh\nexit 1\n' >"$BATS_TEST_TMPDIR/stubs/python3"
  chmod +x "$BATS_TEST_TMPDIR/stubs/python3"
  run --separate-stderr env PATH="$BATS_TEST_TMPDIR/stubs:$PATH" GITHUB_PATH="$BATS_TEST_TMPDIR/github-path" \
    GITHUB_ENV="$BATS_TEST_TMPDIR/github-env" "$checkout/scripts/self-report.sh" --setup-only --print-env
  [ "$status" -eq 1 ]
  [[ "$stderr" == *'the Python environment'* ]]
  [[ "$output" == *"export PATH="* ]]
  [ ! -e "$BATS_TEST_TMPDIR/github-path" ]
}

@test "without --print-env a failed download ends the setup before the next step" {
  printf '#!/bin/sh\nexit 7\n' >"$checkout/scripts/ci-tools.sh"
  run "$checkout/scripts/self-report.sh" --setup-only
  [ "$status" -eq 7 ]
  [ ! -e "$PIP_CALLS" ]
}

@test "ci-tools installs the tools after one it cannot download, and names that one" {
  mkdir "$BATS_TEST_TMPDIR/stubs"
  # The network: go.dev refuses, and the digest check passes for what the others return.
  cat >"$BATS_TEST_TMPDIR/stubs/curl" <<'SH'
#!/bin/sh
case "$*" in *proxy.golang.org*) exit 22 ;; esac
while [ "$1" != -o ]; do shift; done
printf '#!/bin/sh\n' >"$2"
SH
  printf '#!/bin/sh\ncat >/dev/null\n' >"$BATS_TEST_TMPDIR/stubs/sha256sum"
  chmod +x "$BATS_TEST_TMPDIR/stubs/"*
  run env PATH="$BATS_TEST_TMPDIR/stubs:$PATH" "$repo/scripts/ci-tools.sh" "$BATS_TEST_TMPDIR/bin" gofmt opa
  [ "$status" -eq 1 ]
  [[ "$output" == *'cannot install gofmt from https://proxy.golang.org/'*'not installed: gofmt' ]]
  [ -x "$BATS_TEST_TMPDIR/bin/opa" ]
  [ -f "$BATS_TEST_TMPDIR/bin/.ci-tools/opa" ]
  [ ! -e "$BATS_TEST_TMPDIR/bin/.ci-tools/gofmt" ]
}

@test "ci-tools refuses a download whose digest differs" {
  mkdir "$BATS_TEST_TMPDIR/stubs"
  printf '#!/bin/sh\nwhile [ "$1" != -o ]; do shift; done\necho tampered >"$2"\n' >"$BATS_TEST_TMPDIR/stubs/curl"
  chmod +x "$BATS_TEST_TMPDIR/stubs/curl"
  run env PATH="$BATS_TEST_TMPDIR/stubs:$PATH" "$repo/scripts/ci-tools.sh" "$BATS_TEST_TMPDIR/bin" opa
  [ "$status" -eq 1 ]
  [[ "$output" == *'cannot install opa from https://github.com/'* ]]
  [ ! -e "$BATS_TEST_TMPDIR/bin/opa" ]
  [ ! -e "$BATS_TEST_TMPDIR/bin/.ci-tools/opa" ]
}

@test "ci-tools removes the copy from an earlier pin when the new one cannot be downloaded" {
  mkdir -p "$BATS_TEST_TMPDIR/stubs" "$BATS_TEST_TMPDIR/bin/.ci-tools"
  printf '#!/bin/sh\nexit 22\n' >"$BATS_TEST_TMPDIR/stubs/curl"
  chmod +x "$BATS_TEST_TMPDIR/stubs/curl"
  touch "$BATS_TEST_TMPDIR/bin/opa" "$BATS_TEST_TMPDIR/bin/ocr"
  echo 'https://example.com/old-opa 00' >"$BATS_TEST_TMPDIR/bin/.ci-tools/opa"
  run env PATH="$BATS_TEST_TMPDIR/stubs:$PATH" "$repo/scripts/ci-tools.sh" "$BATS_TEST_TMPDIR/bin" opa ocr
  [ "$status" -eq 1 ]
  [ ! -e "$BATS_TEST_TMPDIR/bin/opa" ]
  [ ! -e "$BATS_TEST_TMPDIR/bin/.ci-tools/opa" ]
  # Nothing recorded this one, so it is not the script's to delete.
  [ -e "$BATS_TEST_TMPDIR/bin/ocr" ]
}

@test "ci-tools leaves no part of a tool whose archive fails to unpack" {
  mkdir "$BATS_TEST_TMPDIR/stubs"
  printf '#!/bin/sh\nwhile [ "$1" != -o ]; do shift; done\ntouch "$2"\n' >"$BATS_TEST_TMPDIR/stubs/curl"
  printf '#!/bin/sh\ncat >/dev/null\n' >"$BATS_TEST_TMPDIR/stubs/sha256sum"
  # A full disk: tar writes the start of the file, then fails.
  cat >"$BATS_TEST_TMPDIR/stubs/tar" <<'SH'
#!/bin/sh
while [ "$1" != -C ]; do shift; done
echo partial >"$2/vale"
exit 2
SH
  chmod +x "$BATS_TEST_TMPDIR/stubs/"*
  run env PATH="$BATS_TEST_TMPDIR/stubs:$PATH" "$repo/scripts/ci-tools.sh" "$BATS_TEST_TMPDIR/bin" vale
  [ "$status" -eq 1 ]
  [[ "$output" == *'not installed: vale'* ]]
  [ ! -e "$BATS_TEST_TMPDIR/bin/vale" ]
}

@test "ci-tools removes the advisory database of an earlier pin when the new one cannot be fetched" {
  mkdir -p "$BATS_TEST_TMPDIR/stubs" "$BATS_TEST_TMPDIR/bin/.ci-tools" "$BATS_TEST_TMPDIR/bin/osv-scalibr/crates.io"
  printf '#!/bin/sh\nexit 128\n' >"$BATS_TEST_TMPDIR/stubs/git"
  chmod +x "$BATS_TEST_TMPDIR/stubs/git"
  touch "$BATS_TEST_TMPDIR/bin/osv-scalibr/crates.io/all.zip"
  echo 'https://example.com/old 00' >"$BATS_TEST_TMPDIR/bin/.ci-tools/rustsec-osv"
  run env PATH="$BATS_TEST_TMPDIR/stubs:$PATH" "$repo/scripts/ci-tools.sh" "$BATS_TEST_TMPDIR/bin" rustsec-osv
  [ "$status" -eq 1 ]
  [ ! -e "$BATS_TEST_TMPDIR/bin/osv-scalibr/crates.io/all.zip" ]
  [ ! -e "$BATS_TEST_TMPDIR/bin/.ci-tools/rustsec-osv" ]
}

@test "ci-tools fails when a directory holds a tool's name" {
  mkdir -p "$BATS_TEST_TMPDIR/stubs" "$BATS_TEST_TMPDIR/bin/opa" "$BATS_TEST_TMPDIR/bin/vale"
  mkdir "$BATS_TEST_TMPDIR/archive"
  echo tool >"$BATS_TEST_TMPDIR/archive/vale"
  tar -czf "$BATS_TEST_TMPDIR/vale.tgz" -C "$BATS_TEST_TMPDIR/archive" vale
  printf '#!/bin/sh\nwhile [ "$1" != -o ]; do shift; done\ncp "%s" "$2"\n' "$BATS_TEST_TMPDIR/vale.tgz" >"$BATS_TEST_TMPDIR/stubs/curl"
  printf '#!/bin/sh\ncat >/dev/null\n' >"$BATS_TEST_TMPDIR/stubs/sha256sum"
  chmod +x "$BATS_TEST_TMPDIR/stubs/"*
  run env PATH="$BATS_TEST_TMPDIR/stubs:$PATH" "$repo/scripts/ci-tools.sh" "$BATS_TEST_TMPDIR/bin" vale opa
  [ "$status" -eq 1 ]
  [[ "$output" == *'not installed: vale opa'* ]]
  [ ! -e "$BATS_TEST_TMPDIR/bin/.ci-tools/vale" ]
  [ ! -e "$BATS_TEST_TMPDIR/bin/.ci-tools/opa" ]
}

@test "ci-tools ends with status 2 on an unknown tool" {
  run "$repo/scripts/ci-tools.sh" "$BATS_TEST_TMPDIR/bin" nope
  [ "$status" -eq 2 ]
  [ "$output" = 'unknown tool nope' ]
}

@test "parity aborts with the actual error when the isolated Python oracle cannot import its deps" {
  python3 -m venv --without-pip "$BATS_TEST_TMPDIR/isolated"
  run env SEIKIKA_PARITY_PYTHON="$BATS_TEST_TMPDIR/isolated/bin/python3" \
    cargo run --quiet --locked --manifest-path "$repo/Cargo.toml" \
    -p seikika-maintainer-facts --example execution -- parity
  [ "$status" -eq 2 ]
  [[ "$output" == *"Python oracle failed"* ]]
  [[ "$output" == *"No module named 'jsonschema'"* ]]
  [[ "$output" == *"--require-hashes -r"*"examples/reference-portal/tools/requirements.txt"* ]]
}

@test "a failed frozen install stops site regeneration before build or publish" {
  printf '#!/bin/sh\necho "$*"\nexit 34\n' >"$BATS_TEST_TMPDIR/pnpm"
  chmod +x "$BATS_TEST_TMPDIR/pnpm"
  PATH="$BATS_TEST_TMPDIR:$PATH" run bash "$BATS_TEST_DIRNAME/../../scripts/regen-site-report.sh"
  [ "$status" -eq 34 ]
  [ "$output" = "install --frozen-lockfile" ]
}

@test "tool panels restore startup logging and stop when the portal exits before readiness" {
  mkdir -p "$checkout/examples/tool-panels/catalog" "$SEIKIKA_BIN_DIR/examples"
  cp "$repo/scripts/tool-panels-acceptance.sh" "$checkout/scripts/"
  touch "$checkout/examples/tool-panels/seikika.yaml"
  printf '#!/bin/sh\nexit 0\n' >"$SEIKIKA_BIN_DIR/cargo"
  printf '#!/bin/sh\necho http://127.0.0.1:1\n' >"$SEIKIKA_BIN_DIR/examples/mock-tools"
  cp "$SEIKIKA_BIN_DIR/examples/mock-tools" "$SEIKIKA_BIN_DIR/examples/mock-argocd"
  cat >"$SEIKIKA_BIN_DIR/seikika" <<'MOCK'
#!/bin/sh
if [ "$1" = serve ]; then
  echo "log level $RUST_LOG"
  echo "http://127.0.0.1:1"
  exit 27
fi
MOCK
  printf '#!/bin/sh\nexit 7\n' >"$SEIKIKA_BIN_DIR/curl"
  chmod +x "$SEIKIKA_BIN_DIR/"{cargo,seikika,curl,examples/mock-*}
  run env PATH="$SEIKIKA_BIN_DIR:$PATH" RUST_LOG=error bash "$checkout/scripts/tool-panels-acceptance.sh"
  [ "$status" -eq 1 ]
  [[ "$output" == *"the portal did not become ready: log level info"* ]]
}
