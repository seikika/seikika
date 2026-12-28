#!/usr/bin/env bash
# Run the tests of some crates with their binaries side by side, where `cargo test` runs one after
# another. It leaves out doc tests and ignored tests. Some tests start other programs of this
# repository, which `mise run build` makes.
# Usage: scripts/test-crates.sh CRATE...
set -euo pipefail
cd "$(dirname "$0")/.."
(($# > 0)) || {
  echo "usage: $0 CRATE... (e.g. seikika-api)" >&2
  exit 2
}
command -v jq >/dev/null || {
  echo "jq is needed to read what Cargo built" >&2
  exit 2
}
# As under `cargo test`, a test that calls Cargo elsewhere gets the toolchain of this repository.
if [ -z "${RUSTUP_TOOLCHAIN:-}" ] && command -v rustup >/dev/null; then
  RUSTUP_TOOLCHAIN=$(rustup show active-toolchain | cut -d' ' -f1)
  export RUSTUP_TOOLCHAIN
fi
logs=$(mktemp -d)
trap 'rm -rf "$logs"' EXIT
export logs
packages=()
for crate in "$@"; do packages+=(-p "$crate"); done
cargo test --locked --all-features --tests --no-run --message-format=json-render-diagnostics \
  "${packages[@]}" >"$logs/built"
jq -j 'select(.profile.test? and .executable) | "\(.manifest_path | rtrimstr("/Cargo.toml"))\t\(.executable)\u0000"' \
  "$logs/built" >"$logs/list"
[ -s "$logs/list" ] || {
  echo "no test binary in $*" >&2
  exit 1
}

one() { # as `cargo test` does it: in the directory of the package
  local dir=${1%%$'\t'*} binary=${1#*$'\t'}
  local name=${binary##*/}
  local label="${dir##*/} ${name%-*}"
  cd "$dir"
  if CARGO_MANIFEST_DIR=$dir "$binary" >"$logs/$name.log" 2>&1 </dev/null; then
    echo "ok      $label: $(grep -Eo '[0-9]+ passed.*[0-9]+ ignored|finished in .*' "$logs/$name.log" | paste -sd' ')"
  else
    printf 'FAILED  %s\n%s\n' "$label" "$(grep -v '^test .* ok$' "$logs/$name.log")"
    return 1
  fi
}
export -f one
xargs -0 -P "$(nproc)" -n 1 bash -c 'one "$1"' _ <"$logs/list"
