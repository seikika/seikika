#!/usr/bin/env bats

setup() {
  installer="$BATS_TEST_DIRNAME/../../actions/report/install.sh"
  export SEIKIKA_REPO=seikika/seikika SEIKIKA_VERSION=0.6.0
  export SEIKIKA_BIN="$BATS_TEST_TMPDIR/installed" SEIKIKA_EXTRA=
  export RUNNER_OS=Linux RUNNER_ARCH=X64
  export MOCK_MODE=public
  export FIXTURE="$BATS_TEST_TMPDIR/assets" DOWNLOADS="$BATS_TEST_TMPDIR/downloads"
  local stubs="$BATS_TEST_TMPDIR/stubs"
  mkdir -p "$FIXTURE" "$stubs"
  export PATH="$stubs:$PATH"

  for app in seikika-cli seikika-connector-workspace seikika-connector-assessments seikika-connector-federation \
    seikika-connector-runner seikika-file-facts seikika-data-facts seikika-npm-facts seikika-cargo-facts seikika-workflow-facts seikika-betterer seikika-storybook seikika-pnpm-expo seikika-meta-signals seikika-connector-tokei; do
    local platform="$app-x86_64-unknown-linux-gnu"
    local binary="$app"
    if [[ "$app" == seikika-cli ]]; then binary=seikika; fi
    mkdir -p "$FIXTURE/$platform"
    printf '#!/bin/sh\nprintf "seikika 0.6.0\\n"\n' >"$FIXTURE/$platform/$binary"
    chmod +x "$FIXTURE/$platform/$binary"
    (cd "$FIXTURE" && tar -cJf "$platform.tar.xz" "$platform" && sha256sum "$platform.tar.xz" >"$platform.tar.xz.sha256")
  done

  cat >"$stubs/curl" <<'SCRIPT'
#!/usr/bin/env bash
set -euo pipefail
[[ $# == 6 && "$4" == -o && "$6" == https://github.com/seikika/seikika/releases/download/v"$SEIKIKA_VERSION"/* ]]
file=${6##*/}
printf 'curl %s\n' "$file" >> "$DOWNLOADS"
[[ "$MOCK_MODE" != private && "$MOCK_MODE" != unavailable ]] || exit 22
cp "$FIXTURE/$file" "$5"
SCRIPT
  cat >"$stubs/gh" <<'SCRIPT'
#!/usr/bin/env bash
set -euo pipefail
[[ $# == 12 && "$1 $2 $3" == "release download v0.6.0" && "$6" == --dir && "$8" == --pattern ]]
printf 'gh %s\n' "$9" >> "$DOWNLOADS"
[[ "$MOCK_MODE" == private ]] || exit 17
cp "$FIXTURE/$9" "$FIXTURE/${11}" "$7"
SCRIPT
  chmod +x "$stubs/curl" "$stubs/gh"
}

@test "public assets install even when the GitHub API refuses release queries" {
  run bash "$installer"
  [ "$status" -eq 0 ]
  grep -Fx 'curl seikika-cli-x86_64-unknown-linux-gnu.tar.xz.sha256' "$DOWNLOADS"
  [ "$(grep -c '^gh ' "$DOWNLOADS")" -eq 0 ]
  [ -x "$SEIKIKA_BIN/seikika-connector-workspace" ]
  run "$SEIKIKA_BIN/seikika"
  [ "$status" -eq 0 ]
  [ "$output" = 'seikika 0.6.0' ]
}

@test "private assets still use authenticated GitHub downloads" {
  export MOCK_MODE=private
  run bash "$installer"
  [ "$status" -eq 0 ]
  grep -Fx 'gh seikika-cli-x86_64-unknown-linux-gnu.tar.xz' "$DOWNLOADS"
  [ -x "$SEIKIKA_BIN/seikika" ]
}

@test "an invalid public checksum stops installation" {
  printf '%064d  %s\n' 0 seikika-cli-x86_64-unknown-linux-gnu.tar.xz >"$FIXTURE/seikika-cli-x86_64-unknown-linux-gnu.tar.xz.sha256"
  run bash "$installer"
  [ "$status" -eq 2 ]
  [[ "$output" == *'checksum mismatch'* ]]
  [ ! -e "$SEIKIKA_BIN/seikika" ]
}

@test "a missing required archive fails installation" {
  export MOCK_MODE=unavailable
  run bash "$installer"
  [ "$status" -eq 17 ]
  [ ! -e "$SEIKIKA_BIN/seikika" ]
}

@test "checkout inspection ships with the runner from 0.17" {
  export SEIKIKA_VERSION=0.17.0
  run bash "$installer"
  [ "$status" -eq 0 ]
  [ -x "$SEIKIKA_BIN/seikika-connector-runner" ]
  [ -x "$SEIKIKA_BIN/seikika-file-facts" ]
  [ -x "$SEIKIKA_BIN/seikika-pnpm-expo" ]
  [ ! -e "$SEIKIKA_BIN/seikika-connector-workspace" ]
  ! grep -q 'seikika-connector-workspace' "$DOWNLOADS"
}
