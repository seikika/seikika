#!/usr/bin/env bats
# Run bats tests/shell/check-cli-size.bats with Bash, GNU coreutils, tar and
# xz. The build cases stub Cargo in a private directory. A nonzero exit
# means a gate contract failed. These tests never build release artifacts.

setup() {
  cd "$BATS_TEST_DIRNAME/../.." || return
  tool=scripts/check-cli-size.sh
  export PROGRAM="$BATS_TEST_TMPDIR/test executable"
  printf '#!/bin/sh\nexit 0\n' >"$PROGRAM"
  chmod +x "$PROGRAM"
  archive="$BATS_TEST_TMPDIR/standard archive.tar.xz"
}

@test "size gate accepts exact limits and rejects the next byte" {
  run bash "$tool" controls
  [ "$status" -eq 0 ]
  [[ "$output" == *"limit 100000000"* ]]
  [[ "$output" == *"limit 15000000"* ]]
  [[ "$output" == *"limit 20230732"* ]]
  [[ "$output" == *"limit 13937480"* ]]
  [[ "$output" == *"limit 3000000"* ]]
}

@test "the package rehearsal checks the actual member and cannot replace a file" {
  run bash "$tool" package "$PROGRAM" "$archive"
  [ "$status" -eq 0 ]
  [[ "$output" == *"$(wc -c <"$PROGRAM") bytes"* ]]
  original=$(sha256sum "$archive")
  run bash "$tool" package "$tool" "$archive"
  [ "$status" -ne 0 ]
  [ "$original" = "$(sha256sum "$archive")" ]
  run bash "$tool" archive "$archive"
  [ "$status" -eq 0 ]
}

@test "a regression in any standalone distribution blocks release" {
  bash "$tool" package "$PROGRAM" "$archive"
  bins=("$PROGRAM" "$PROGRAM" "$PROGRAM")
  run bash "$tool" check "${bins[@]}" "$archive"
  [ "$status" -eq 0 ]
  limits=(30000000 52000000 100000000)
  for i in 0 1 2; do
    bins[$i]="$BATS_TEST_TMPDIR/large"
    truncate -s "$((limits[i] + 1))" "${bins[$i]}"
    run bash "$tool" check "${bins[@]}" "$archive"
    [ "$status" -ne 0 ]
    [[ "$output" == *"oversized"* ]]
    bins[$i]="$PROGRAM"
  done
  truncate -s 15000001 "$archive"
  run bash "$tool" archive "$archive"
  [ "$status" -ne 0 ]
  [[ "$output" == *"oversized download"* ]]
}

@test "the build gate exercises each variant and both complete engine tests" {
  export CARGO_TARGET_DIR="$BATS_TEST_TMPDIR/build"
  mkdir -p "$CARGO_TARGET_DIR/dist"
  export PATH="$BATS_TEST_TMPDIR:$PATH"
  export CALLS="$BATS_TEST_TMPDIR/calls"
  cat >"$BATS_TEST_TMPDIR/cargo" <<'STUB'
#!/bin/bash
echo "${SEIKIKA_SQL_ENGINE:-default} $*" >>"$CALLS"
if [[ $1 == test && $* == *--no-default-features* && ${FAIL_LITE:-0} == 1 ]]; then exit 43; fi
if [[ $1 == build ]]; then cp "$PROGRAM" "$CARGO_TARGET_DIR/dist/seikika"; fi
STUB
  chmod +x "$BATS_TEST_TMPDIR/cargo"
  unset SEIKIKA_BASELINE_022 SEIKIKA_SQL_ENGINE
  run bash "$tool" build
  [ "$status" -eq 0 ]
  grep -q 'build .*--features datafusion-engine' "$CALLS"
  if [[ $(uname -sm) == 'Linux x86_64' ]]; then
    diff -u - "$CALLS" <<'EXPECTED'
default build --profile dist --locked -p seikika-cli --bin seikika --no-default-features
default test --locked --profile dist -p seikika-cli --no-default-features --tests
default build --profile dist --locked -p seikika-cli --bin seikika --no-default-features --features client
default test --locked --profile dist -p seikika-cli --no-default-features --features client --tests
default build --profile dist --locked -p seikika-cli --bin seikika
default build --profile dist --locked -p seikika-cli --bin seikika --features datafusion-engine
default test --locked --profile dist -p seikika-cli --features datafusion-engine --test sql_core --test sql
datafusion test --locked --profile dist -p seikika-cli --features datafusion-engine --test sql
EXPECTED
    : >"$CALLS"
    FAIL_LITE=1 run bash "$tool" build
    [ "$status" -eq 43 ]
    [ "$(wc -l <"$CALLS")" -eq 2 ]
    cat >"$BATS_TEST_TMPDIR/node" <<'STUB'
#!/bin/bash
[[ $# == 5 && $1 == benchmark/sql-packaging.mts && $2 == "$PROGRAM" ]] || exit 13
[[ -x $3 && -x $4 && -x $5 && ${3##*/} == lite && ${4##*/} == standard && ${5##*/} == complete ]] || exit 14
echo '{"samples_us":[123]}'
exit 42
STUB
    chmod +x "$BATS_TEST_TMPDIR/node"
    export SEIKIKA_TRIALS_DIR="$BATS_TEST_TMPDIR"
    SEIKIKA_BASELINE_022="$PROGRAM" run bash "$tool" build
    [ "$status" -eq 42 ]
    grep -Fxq '{"samples_us":[123]}' "$BATS_TEST_TMPDIR"/seikika-trials.*.json
    [[ "$output" == *"download"* ]]
  fi
}

@test "usage errors stop before build or packaging" {
  for args in "build extra" "archive" "package bin" "check a b" "controls extra" "other"; do
    read -ra argv <<<"$args"
    run bash "$tool" "${argv[@]}"
    [ "$status" -eq 2 ]
    [[ "$output" == *"usage:"* ]]
  done
}

@test "a directory or link cannot masquerade as a small executable" {
  bash "$tool" package "$PROGRAM" "$archive"
  ln -s "$PROGRAM" "$BATS_TEST_TMPDIR/link"
  for invalid in "$BATS_TEST_TMPDIR" "$BATS_TEST_TMPDIR/link" "$BATS_TEST_TMPDIR/missing"; do
    run bash "$tool" check "$PROGRAM" "$invalid" "$PROGRAM" "$archive"
    [ "$status" -eq 1 ]
    [[ "$output" == *"$invalid"* ]]
  done
}

@test "role staging rejects oversized, duplicate and linked programs before running them" {
  local role
  export SENTINEL="$BATS_TEST_TMPDIR/executed"
  local source="$BATS_TEST_TMPDIR/inputs" dest="$BATS_TEST_TMPDIR/new release"
  printf '#!/bin/bash\ntouch %q\n' "$SENTINEL" >"$PROGRAM"
  for role in lite client standard complete; do
    mkdir -p "$source/$role"
    cp "$PROGRAM" "$source/$role/seikika"
  done
  truncate -s 9000001 "$source/client/seikika"
  run bash "$tool" stage "$source" "$dest"
  [ "$status" -ne 0 ]
  [[ "$output" == *"oversized client"* ]]
  cp "$PROGRAM" "$source/client/seikika"
  run bash "$tool" stage "$source" "$dest"
  [ "$status" -ne 0 ]
  [[ "$output" == *"duplicate executable"* ]]
  [ ! -e "$SENTINEL" ]
  [ ! -e "$dest" ]
  ln -sf "$PROGRAM" "$source/client/seikika"
  run bash "$tool" stage "$source" "$dest"
  [ "$status" -ne 0 ]
  [[ "$output" == *"regular file"* ]]
  mkdir "$dest"
  run bash "$tool" stage "$source" "$dest"
  [ "$status" -ne 0 ]
  [[ "$output" == *"new output directory"* ]]
  [ ! -e "$SENTINEL" ]
}
