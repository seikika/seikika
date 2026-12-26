#!/usr/bin/env bash
# Inputs embedded by crates/seikika-api/src/ui.rs and crates/seikika-cli/src/report.rs.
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
