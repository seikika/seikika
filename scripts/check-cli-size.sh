#!/usr/bin/env bash
# Linux x86-64 GNU distribution budgets, decimal bytes. Run from repository root.
# build (default) replaces Cargo's target/dist/seikika for each variant.
# CARGO_TARGET_DIR can relocate target. Set SEIKIKA_BASELINE_022 to the
# verified 0.22 CLI to run the paired command and contract benchmark.
# Set SEIKIKA_TRIALS_DIR to an existing directory to keep benchmark samples
# even on a failed gate. Each run creates a new seikika-trials.*.json.
# controls checks the boundary fixtures. archive FILE checks a shipped tar.xz.
# package STANDARD NEW.tar.xz creates and checks a local rehearsal archive.
# Set SEIKIKA_DISTRIBUTIONS_DIR to a new directory for the default, client and DataFusion Linux archives.
# stage SOURCE OUTPUT runs trusted SOURCE/{lite,client,standard,complete}/seikika
# through the same release checks and packages them into a new directory.
# Set SEIKIKA_BASELINE_MAIN and SEIKIKA_BASELINE_022 to compare the pinned binaries.
# check LITE STANDARD COMPLETE ARCHIVE checks existing outputs.
# Use Bash and GNU coreutils. All modes except standalone binary checks need
# tar and xz. build also needs Cargo, plus Node 24 and jq for the comparison.
# Supply regular files directly. Links and directories are rejected.
# Exit 0 on success, 2 for usage errors and nonzero on any failed check.
set -euo pipefail
export LC_ALL=C
unset XZ_OPT XZ_DEFAULTS TAR_OPTIONS
name=seikika-cli-x86_64-unknown-linux-gnu

usage() {
  echo "usage: $0 [build | controls | archive FILE | package STANDARD NEW.tar.xz | stage SOURCE OUTPUT | check LITE STANDARD COMPLETE ARCHIVE]" >&2
  exit 2
}

regular() {
  if [[ ! -f $1 || -L $1 ]]; then
    echo "Expected a regular file, got: $1" >&2
    return 1
  fi
}

check_file() {
  local bytes
  regular "$2" || return 1
  bytes=$(stat -c %s -- "$2") || return 1
  check_bytes "$1" "$bytes"
}

check_bytes() {
  local limit
  case "$1" in
    lite) limit=30000000 ;;
    client) limit=9000000 ;;
    client-xz) limit=3000000 ;;
    standard-xz) limit=13937480 ;;
    complete-xz) limit=20230732 ;;
    standard) limit=52000000 ;;
    complete) limit=100000000 ;;
    download) limit=15000000 ;;
    *) return 1 ;;
  esac
  printf '%-10s %10d bytes (limit %d)\n' "$1" "$2" "$limit"
  if [[ ! $2 =~ ^[1-9][0-9]*$ ]] || (($2 > limit)); then
    echo "Invalid or oversized $1 artifact" >&2
    return 1
  fi
}

check_archive() {
  local bytes members
  check_file download "$1" || return 1
  # Stream only the expected member. Never unpack or execute a restored artifact.
  members=$(tar -tJf "$1" | grep -Exc "$name/seikika") || return 1
  [[ $members == 1 ]] || return 1
  bytes=$(tar -xOJf "$1" "$name/seikika" | wc -c) || return 1
  tar -xOJf "$1" "$name/LICENSE" | cmp - crates/seikika-cli/LICENSE || return 1
  check_bytes standard "$bytes"
}

package() {
  regular "$1"
  mkdir -p "$work/$name"
  cp -- "$1" "$work/$name/seikika"
  cp crates/seikika-cli/{README.md,LICENSE} CHANGELOG.md "$work/$name/"
  # cargo-dist uses one LZMA2 stream with a 64 MiB dictionary.
  # Default tar -J can split the input into independent 24 MiB blocks.
  (
    set -C
    tar -C "$work" -cf - "$name" | xz -T1 -9 -c >"$2"
  )
  check_archive "$2"
}

build_variant() {
  local variant=$1
  shift
  cargo build --profile dist --locked -p seikika-cli --bin seikika "$@"
  local bin="${CARGO_TARGET_DIR:-target}/dist/seikika"
  check_file "$variant" "$bin"
  cp "$bin" "$work/$variant"
  "$bin" sql --engine sqlite --budget 0 'SELECT 1 AS n'
  if [[ $variant == standard ]]; then
    package "$bin" "$work/$name.tar.xz"
  elif [[ $variant == complete ]]; then
    "$bin" sql --engine datafusion --budget 0 'SELECT 1 AS n'
  fi
}

# Stage one replacement executable per archive. Upload only after all checks.
stage_distributions() {
  local source=$1 output=$2 role filename
  local payload="$work/payload" archives="$work/archives"
  local roles=(lite client standard complete)
  if [[ -e $output || -L $output ]]; then
    echo "Choose a new output directory" >&2
    return 1
  fi
  mkdir "$payload" "$archives"
  for role in "${roles[@]}"; do
    check_file "$role" "$source/$role/seikika"
    test -x "$source/$role/seikika"
    mkdir "$payload/$role"
    install -m755 "$source/$role/seikika" "$payload/$role/seikika"
    install -m644 crates/seikika-cli/{README.md,LICENSE} CHANGELOG.md "$payload/$role/"
  done
  node benchmark/cli-distributions.mts --controls | cmp - benchmark/cli-distributions.json
  node benchmark/cli-distributions.mts --verify "$payload"
  if [[ -n ${SEIKIKA_BASELINE_MAIN:-} ]]; then
    local trials
    trials=$(mktemp "${SEIKIKA_TRIALS_DIR:-$work}/seikika-trials.XXXXXXXX.json")
    node benchmark/cli-distributions.mts "${SEIKIKA_BASELINE_022:?}" "$SEIKIKA_BASELINE_MAIN" "$payload" >"$trials"
    jq '{dx,input,failures}' "$trials"
  fi
  for role in "${roles[@]}"; do
    # Keep SQL-only source compatibility under test without distributing another archive.
    [[ $role != lite ]] || continue
    filename="seikika-cli-$role-x86_64-unknown-linux-gnu"
    tar --sort=name --mtime=@0 --owner=0 --group=0 --numeric-owner --mode='u+rwX,go+rX,go-w' \
      -C "$payload" --transform="s,^$role,$filename," -cf - "$role" | xz -T1 --x86 --lzma2=preset=9 -c >"$archives/$filename.tar.xz"
    check_file "$role-xz" "$archives/$filename.tar.xz"
    tar -xOJf "$archives/$filename.tar.xz" "$filename/seikika" | cmp - "$payload/$role/seikika"
    tar -xOJf "$archives/$filename.tar.xz" "$filename/LICENSE" | cmp - crates/seikika-cli/LICENSE
  done
  (
    cd "$archives"
    sha256sum -- ./*.tar.xz >SHA256SUMS
    sha256sum -c SHA256SUMS
  )
  mkdir -- "$output"
  mv -- "$archives"/*.tar.xz "$output/"
  mv -- "$archives/SHA256SUMS" "$output/"
}

build_distributions() {
  local role
  local source="$work/binaries"
  for role in lite standard complete client; do
    mkdir -p "$source/$role"
    cp "$work/$role" "$source/$role/seikika"
  done
  stage_distributions "$source" "$1"
}

controls() {
  local variant max
  while read -r variant max; do
    check_bytes "$variant" "$max"
    if check_bytes "$variant" "$((max + 1))" 2>/dev/null; then exit 1; fi
    if check_bytes "$variant" 0 2>/dev/null; then exit 1; fi
  done <<'LIMITS'
lite 30000000
client 9000000
client-xz 3000000
standard-xz 13937480
complete-xz 20230732
standard 52000000
complete 100000000
download 15000000
LIMITS
  local archive="$work/fixture.tar.xz"
  # System utilities may be symlinks on multicall coreutils installations.
  printf '#!/bin/sh\nexit 0\n' >"$work/program"
  chmod +x "$work/program"
  package "$work/program" "$archive"
  tar -C "$work" -cJf "$archive" "$name/seikika" "$name/seikika"
  if check_archive "$archive"; then exit 1; fi
  tar -C "$work" -cJf "$archive" "$name/LICENSE"
  if check_archive "$archive"; then exit 1; fi
  tar -C "$work" -cJf "$archive" "$name/seikika"
  if check_archive "$archive" 2>/dev/null; then exit 1; fi
  truncate -s 7 "$archive"
  if check_archive "$archive" 2>/dev/null; then exit 1; fi
}

if (($# == 0)); then set -- build; fi
case "$1" in
  build | controls) (($# == 1)) || usage ;;
  archive) (($# == 2)) || usage ;;
  package | stage) (($# == 3)) || usage ;;
  check) (($# == 5)) || usage ;;
  *) usage ;;
esac

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
case "$1" in
  build)
    if [[ $(uname -sm) != 'Linux x86_64' ]]; then
      cargo build --locked --profile dist -p seikika-cli --bin seikika --features datafusion-engine
      exit 0
    fi
    controls
    build_variant lite --no-default-features
    cargo test --locked --profile dist -p seikika-cli --no-default-features --tests
    build_variant client --no-default-features --features client
    cargo test --locked --profile dist -p seikika-cli --no-default-features --features client --tests
    build_variant standard
    build_variant complete --features datafusion-engine
    tests=(test --locked --profile dist -p seikika-cli --features datafusion-engine)
    cargo "${tests[@]}" --test sql_core --test sql
    SEIKIKA_SQL_ENGINE=datafusion cargo "${tests[@]}" --test sql
    if [[ -n ${SEIKIKA_BASELINE_022:-} ]]; then
      trials="$work/trials.json"
      if [[ -n ${SEIKIKA_TRIALS_DIR:-} ]]; then
        trials=$(mktemp "$SEIKIKA_TRIALS_DIR/seikika-trials.XXXXXXXX.json")
      fi
      node benchmark/sql-packaging.mts "$SEIKIKA_BASELINE_022" "$work/lite" "$work/standard" "$work/complete" >"$trials"
      jq '{dx, input, pressure: .pressure | map_values(del(.elapsedUs)), results: .results | map_values(del(.samples_us))}' "$trials"
    fi
    if [[ -n ${SEIKIKA_DISTRIBUTIONS_DIR:-} ]]; then
      build_distributions "$SEIKIKA_DISTRIBUTIONS_DIR"
    fi
    ;;
  stage) stage_distributions "$2" "$3" ;;
  controls) controls ;;
  archive) check_archive "${2:?supply the Linux tar.xz}" ;;
  package) package "${2:?supply the standard binary}" "${3:?supply the output tar.xz}" ;;
  check)
    check_file lite "$2"
    check_file standard "$3"
    check_file complete "$4"
    check_archive "$5"
    ;;
esac
