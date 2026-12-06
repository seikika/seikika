#!/usr/bin/env bash
# Regenerate npm/site/.generated the same way .github/workflows/pages.yml does: build the UI and the
# workspace, then score the portal through scripts/self-report.sh, which installs the pinned tools
# and runs `seikika doctor` first. Without those pins, ci-lint rules become `unknown` and the preview
# diverges from CI (D01M7YAXH89ZJQ7Q4HP77NMHBX8), so use this script instead of a bare report command.
#
# Usage: scripts/regen-site-report.sh
#   SEIKIKA_CI_TOOLS  where to install the pinned tools (default: $TMPDIR/seikika-ci-tools)
set -euo pipefail
cd "$(dirname "$0")/.."

pnpm install --frozen-lockfile
pnpm build
cargo build --locked
scripts/self-report.sh --tree --skip runner,github-actions --baseline .seikika/results.json -o web --out npm/site/.generated
echo "wrote npm/site/.generated/report.json for the Astro report integration"
