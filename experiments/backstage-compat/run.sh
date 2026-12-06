#!/usr/bin/env bash
# Runs every proof in docs/design/backstage-compatibility.md and writes results/.
# Needs Node and npm (Backstage is installed from npm at pinned versions), Python 3 and a
# `cargo build` of this repository (target/debug/seikika and its connector binaries).
#
# Usage: experiments/backstage-compat/run.sh [all|churn|federation|warehouse|adapters|compat]
# Set BS_WORK (Backstage install, default /tmp/bsc) and SEIKIKA_STATE_DIR to move scratch files.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
work="${BS_WORK:-/tmp/bsc}"
what="${1:-all}"
cd "$here"
mkdir -p results "$work"

churn() {
  # The packages as published on 2026-12-06; a later run with newer versions counts more releases.
  local pkgs="$work/pkgs"
  mkdir -p "$pkgs"
  local p
  for p in catalog-model@1.10.3 catalog-client@1.16.4 config@1.3.11 \
    plugin-catalog-backend@4.0.6 plugin-catalog-node@3.0.0 backend-plugin-api@1.12.0 \
    backend-common@0.24.1 backend-defaults@0.19.1 core-plugin-api@1.13.0 \
    frontend-plugin-api@1.0.0 plugin-catalog-react@4.0.0 plugin-scaffolder-node@1.0.1 \
    plugin-search-backend-node@1.4.10 plugin-techdocs-node@2.3.0 \
    plugin-permission-common@0.9.13; do
    local name="${p%@*}"
    if [[ ! -f "$pkgs/$name/package/CHANGELOG.md" ]]; then
      mkdir -p "$pkgs/$name"
      (cd "$pkgs/$name" && npm pack --silent "@backstage/$p" >/dev/null && tar xzf ./*.tgz)
    fi
  done
  python3 surface_churn.py "$pkgs" results/surface-churn.json --since 2024-12-01
}

case "$what" in
  churn) churn ;;
  federation) python3 federation_demo.py results/federation.json ;;
  warehouse) python3 warehouse/measure.py "$work/warehouse" results/warehouse.json ;;
  adapters) python3 adapters_demo.py results/adapters.json ;;
  compat) python3 compat_demo.py results/compat-api.json ;;
  all)
    churn
    python3 federation_demo.py results/federation.json
    python3 warehouse/measure.py "$work/warehouse" results/warehouse.json
    python3 adapters_demo.py results/adapters.json
    python3 compat_demo.py results/compat-api.json
    ;;
  *) echo "usage: $0 [all|churn|federation|warehouse|adapters|compat]" >&2; exit 2 ;;
esac
