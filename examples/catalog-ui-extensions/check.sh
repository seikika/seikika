#!/usr/bin/env bash
# Test the optional module in a local build of the real CLI and portal.
set -euo pipefail

cd "$(dirname "$0")/../.."
example="$PWD/examples/catalog-ui-extensions"
npm --prefix "$example" ci --ignore-scripts --no-audit --no-fund
npm --prefix "$example" test
node --test npm/report-ui/scripts/catalog-registry.test.mjs
npm --prefix "$example" run build
export SEIKIKA_UI_EXTENSIONS="$example/dist/catalog.js"
pnpm check
pnpm build
cargo build --locked
node npm/report-ui/scripts/catalog-extensions.mjs
