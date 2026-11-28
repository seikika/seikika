#!/usr/bin/env bash
# Rehearse a local build and rollback with the same fixture data.
set -euo pipefail
cd "$(dirname "$0")/../.."
example="$PWD/examples/catalog-ui-extensions"
: "${SEIKIKA_OPENFGA_BIN:?Set SEIKIKA_OPENFGA_BIN to the fixture OpenFGA executable}"
unset SEIKIKA_BIN
"$example/check.sh"

review_dir=$(mktemp -d)
trap 'rm -rf "$review_dir"' EXIT
portal_dir=$(TMPDIR="$review_dir" node "$example/fixture.mjs")
target/debug/seikika report "$portal_dir" --fixtures -o html --out "$review_dir/previous.html"

unset SEIKIKA_UI_EXTENSIONS
pnpm build
cargo build --locked
# Both generated asset directories are included in the next binary.
if grep -rFl 'example/release-time' crates/seikika-api/ui-dist crates/seikika-cli/report-dist; then
  echo 'The stock build still contains the example extension' >&2
  exit 1
else
  [[ $? == 1 ]] || exit 1
fi
node npm/report-ui/scripts/catalog-extensions.mjs --previous-report "$review_dir/previous.html"
