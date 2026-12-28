#!/usr/bin/env bash
# Run the tests of some crates with their binaries side by side, where `cargo test` runs one after
# another. It leaves out doc tests and ignored tests.
# Usage: scripts/test-crates.sh CRATE...
set -euo pipefail
cd "$(dirname "$0")/.."
(($# > 0)) || {
  echo "usage: $0 CRATE... (e.g. seikika-api)" >&2
  exit 2
}
logs=$(mktemp -d)
trap 'rm -rf "$logs"' EXIT
export logs
packages=()
for crate in "$@"; do packages+=(-p "$crate"); done
cargo test --locked --lib --bins --tests --no-run --message-format=json-render-diagnostics \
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
  cd "$dir"
  if CARGO_MANIFEST_DIR=$dir "$binary" >"$logs/$name.log" 2>&1 </dev/null; then
    echo "ok      ${name%-*}: $(grep -Eo '[0-9]+ passed.*[0-9]+ ignored|finished in .*' "$logs/$name.log" | paste -sd' ')"
  else
    printf 'FAILED  %s\n%s\n' "${name%-*}" "$(grep -v '^test .* ok$' "$logs/$name.log")"
    return 1
  fi
}
export -f one
xargs -0 -P "$(nproc)" -n 1 bash -c 'one "$1"' _ <"$logs/list"
