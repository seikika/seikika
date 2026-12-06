#!/usr/bin/env bash
# Assemble a Wrangler build context from a portal and the compiled Linux release binaries.
set -euo pipefail

portal_dir=${1:?usage: stage.sh PORTAL_DIR DESTINATION [BINARIES_DIR]}
destination=${2:?usage: stage.sh PORTAL_DIR DESTINATION [BINARIES_DIR]}
example_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
repo_dir=$(cd -- "$example_dir/../.." && pwd)
binaries_dir=${3:-${CARGO_TARGET_DIR:-"$repo_dir/target"}/release}

test -f "$portal_dir/seikika.yaml"
mkdir -p "$destination"
cp -- "$example_dir"/{Dockerfile,worker.mjs,wrangler.toml,.dockerignore,package.json,package-lock.json} "$destination/"
cp -R -T -- "$portal_dir" "$destination/portal"
for binary in seikika seikika-connector-workspace seikika-connector-assessments \
  seikika-connector-federation seikika-connector-github \
  seikika-connector-git-files seikika-connector-gitlab seikika-connector-runner \
  seikika-connector-scim seikika-connector-cloudflare seikika-connector-grafana \
  seikika-connector-tokei seikika-meta-signals; do
  install -D -m 0755 "$binaries_dir/$binary" "$destination/bin/$binary"
done
bash "$repo_dir/scripts/ci-tools.sh" "$destination/bin" openfga

if [[ "$portal_dir" -ef "$example_dir/seikika-forks" ]]; then
  organization="$destination/portal/examples/github-org-federation"
  source="$repo_dir/examples/github-org-federation"
  mkdir -p "$organization" "$destination/portal/packages"
  cp -- "$source"/{public,public-connector,self-publication,repositories,standards,workflows,meta,standards.test}.yaml "$organization/"
  cp -R -- "$source"/{assessments,fixtures} "$organization/"
  cp -R -- "$repo_dir/packages/"{meta-scoring,service-catalog} "$destination/portal/packages/"
  bundle=$(cd -- "$destination/portal" && pwd)
  # The assessment connector verifies citations against these original files.
  (
    cd -- "$repo_dir"
    cp --parents -- .github/CODEOWNERS \
      crates/seikika-connector-federation/src/{github_org,org_workflows}.rs \
      crates/seikika-connect/src/facts/repo.rs \
      docs/decisions/D01M7Y57FVX0XYNGMX0A0XJ4GK9.md "$bundle/"
  )
  sed -i 's|../../github-org-federation/|examples/github-org-federation/|g; s|../../../packages/|packages/|g' \
    "$destination/portal/seikika.yaml"
  bash "$repo_dir/scripts/ci-tools.sh" "$destination/bin" zizmor
  destination=$(cd -- "$destination" && pwd)
  if [[ -n "${SEIKIKA_SELF_REPORT:-}" ]]; then
    install -D -m 0644 -- "$SEIKIKA_SELF_REPORT" "$destination/portal/publications/seikika.json"
  else
    report_dir=$(mktemp -d)
    trap 'rm -rf -- "$report_dir"' EXIT
    # Seikika's own portal reads the unreleased maintainer connector; the image does not ship it.
    install -D -m 0755 -- "$binaries_dir/seikika-connector-maintainer" "$report_dir/tools/seikika-connector-maintainer"
    (
      cd -- "$repo_dir"
      bash scripts/ci-tools.sh "$report_dir/tools" actionlint shellcheck shfmt bats scorecard osv-scanner rustsec-osv mise ocr
      python3 -m venv "$report_dir/python"
      # The task-runner and package-contract adapters read YAML.
      "$report_dir/python/bin/python3" -m pip install -q --require-hashes -r scripts/requirements-report.txt
      export PATH="$report_dir/tools:$report_dir/python/bin:$destination/bin:$PATH"
      # As .github/actions/mise-tasks sets them: mise lists this checkout's tasks and installs nothing.
      export MISE_OFFLINE=1 MISE_TASK_RUN_AUTO_INSTALL=false MISE_TRUSTED_CONFIG_PATHS="$repo_dir"
      export OSV_SCANNER_LOCAL_DB_CACHE_DIRECTORY="$report_dir/tools"
      seikika tools install .seikika --via pip
      seikika report .seikika --skip runner,github-actions --baseline .seikika/results.json -o web --out "$report_dir"
    )
    install -D -m 0644 -- "$report_dir/report.json" "$destination/portal/publications/seikika.json"
  fi
fi
