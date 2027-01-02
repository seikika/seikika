#!/usr/bin/env bash
# Run scripts/port-acceptance.sh with Cargo and built connectors. SEIKIKA_BIN_DIR selects the
# CLI. The conformance mode takes a binary directory and portal path. Success exits 0. Other
# failures exit nonzero.
# Verify the Port fixtures and contracts with the workspace binaries already built.
set -euo pipefail
cd "$(dirname "$0")/.."

# The two-account Rust test starts the stand-ins and supplies their configuration.
if [[ ${1:-} == conformance ]]; then
  exec "$2/seikika" connector test --name acme --portal "$3" -- "$2/seikika-connector-port"
fi

bin=${SEIKIKA_BIN_DIR:-target/debug}
"$bin/seikika" test packages/port/tests
"$bin/seikika" test examples/port-federation
cargo test --locked -p seikika-connector-port -p seikika-surface-port -- --include-ignored
