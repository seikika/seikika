#!/usr/bin/env bash
# Run scripts/check-embedded-assets.sh with optional package paths. Requires sha256sum or
# shasum. Success exits 0. Other failures exit nonzero.
# Inputs embedded by crates/seikika-api/src/ui.rs and crates/seikika-cli/src/report.rs, and whether
# their sources changed since they were built. Usage: check-embedded-assets.sh [PACKAGE...]
# (default: npm/ui npm/report-ui, the packages whose sources to compare).
set -euo pipefail

for asset in \
  crates/seikika-api/ui-dist/assets.rs \
  crates/seikika-api/ui-dist/index.html \
  crates/seikika-api/ui-dist/diagram.html \
  crates/seikika-cli/report-dist/report.html \
  crates/seikika-cli/report-dist/seikika-report.js; do
  if [[ ! -s "$asset" ]]; then
    echo "Missing or empty embedded asset: $asset" >&2
    exit 1
  fi
done

sha256=(sha256sum)
command -v sha256sum >/dev/null || sha256=(shasum -a 256)
[ "$#" -gt 0 ] || set -- npm/ui npm/report-ui
for package in "$@"; do
  record="$package/.embedded-sources"
  # A build restored from a CI artifact has no record.
  if [[ -f "$record" ]] && ! changed=$("${sha256[@]}" --check "$record" 2>&1); then
    echo "The embedded build of $package is out of date: run mise run build. Changed since it was built:" >&2
    # Leave out the unchanged files. Not every sha256sum has --quiet.
    grep -v ': OK$' <<<"$changed" | head -n 5 >&2
    exit 1
  fi
done
