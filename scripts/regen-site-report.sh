#!/usr/bin/env bash
# Regenerate npm/site/.generated the same way .github/workflows/pages.yml does.
#
# Pages CI installs mise 2026.11.14 (.github/actions/mise-tasks), actionlint 1.7.12, osv-scanner
# 2.7.1, Open Code Review 1.14.9 and the pinned RustSec database (scripts/ci-tools.sh), and PyYAML, then zizmor, ruff and coverage.py from the portal's
# pins (seikika tools install). llvm-cov comes from the llvm-tools component
# in rust-toolchain.toml. Node's test runner reports the JavaScript packages.
# runs seikika doctor, then:
#   seikika report .seikika --tree --skip runner,github-actions --baseline .seikika/results.json -o web --out npm/site/.generated
# Without those pins, ci-lint rules become `unknown` and the preview diverges from CI
# (D01M7YAXH89ZJQ7Q4HP77NMHBX8). Use this script instead of a bare report command.
#
# Usage: scripts/regen-site-report.sh
set -euo pipefail
cd "$(dirname "$0")/.."

TOOLS="${SEIKIKA_CI_TOOLS:-${TMPDIR:-/tmp}/seikika-ci-tools}"
scripts/ci-tools.sh "$TOOLS" actionlint scorecard osv-scanner rustsec-osv shellcheck shfmt bats mise ocr
export PATH="$TOOLS:$PATH" OSV_SCANNER_LOCAL_DB_CACHE_DIRECTORY="$TOOLS"
export MISE_OFFLINE=1 MISE_TASK_RUN_AUTO_INSTALL=false MISE_TRUSTED_CONFIG_PATHS="$PWD"

# One venv beside the tools, as stage.sh uses: PyYAML for the task-runner and package-contract
# adapters, then zizmor, ruff and coverage.py from the portal's own pins (tools:). `--via pip`
# because mise, now on PATH, would win `auto`; a venv because a distro Python refuses pip (PEP 668).
python3 -m venv "$TOOLS/python"
"$TOOLS/python/bin/python3" -m pip install -q --require-hashes -r scripts/requirements-report.txt
export PATH="$TOOLS/python/bin:$PATH"
pnpm install --frozen-lockfile
pnpm build
cargo build --locked
target/debug/seikika tools install .seikika --via pip

actionlint -version
zizmor --version
ruff --version
osv-scanner --version
mise --version

target/debug/seikika doctor .seikika
target/debug/seikika report .seikika --tree --skip runner,github-actions --baseline .seikika/results.json -o web --out npm/site/.generated
echo "wrote npm/site/.generated/report.json for the Astro report integration"
