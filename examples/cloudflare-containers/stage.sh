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
cp -- "$example_dir"/{Dockerfile,worker.mjs,reliability.mjs,wrangler.toml,.dockerignore,package.json,package-lock.json} "$destination/"
cp -R -T -- "$portal_dir" "$destination/portal"
for binary in seikika seikika-connector-assessments \
  seikika-connector-federation seikika-connector-github \
  seikika-connector-git-files seikika-connector-gitlab seikika-connector-runner \
  seikika-connector-scim seikika-connector-cloudflare seikika-connector-grafana \
  seikika-file-facts seikika-data-facts seikika-npm-facts seikika-cargo-facts \
  seikika-workflow-facts seikika-betterer seikika-storybook seikika-pnpm-expo \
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
  self_report=${SEIKIKA_SELF_REPORT:-}
  if [[ -z "$self_report" ]]; then
    report_dir=$(mktemp -d)
    trap 'rm -rf -- "$report_dir"' EXIT
    # The same self-report CI and Pages run (scripts/self-report.sh), with these release binaries:
    # Seikika's own portal reads the unreleased maintainer connector, which the image does not ship.
    SEIKIKA_BIN_DIR=$(cd -- "$binaries_dir" && pwd) SEIKIKA_CI_TOOLS="${SEIKIKA_CI_TOOLS:-$report_dir/tools}" \
      bash "$repo_dir/scripts/self-report.sh" --skip runner,github-actions \
      --baseline .seikika/results.json -o web --out "$report_dir"
    self_report="$report_dir/report.json"
  fi
  node "$source/publication.mjs" stage "$self_report" "$destination/portal/publications/seikika.json"
fi
