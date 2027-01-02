#!/usr/bin/env bats
# Run bats tests/shell/embedded-assets.bats from the checkout root with Bash and standard Unix
# tools. The suite exercises bash, node, npm, pnpm. Exit 0 means every case passed. Inspect the
# named case on failure.

setup() {
  scripts="$BATS_TEST_DIRNAME/../../scripts"
  cd "$BATS_TEST_TMPDIR" || return
  mkdir -p scripts npm/ui/src npm/ui-kit/src crates/seikika-api/ui-dist crates/seikika-cli/report-dist
  cp "$scripts/check-embedded-assets.sh" "$scripts/embedded-sources.mjs" scripts/
  for file in api/ui-dist/assets.rs api/ui-dist/index.html api/ui-dist/diagram.html cli/report-dist/embedded.html cli/report-dist/embedded.js cli/report-dist/report.html cli/report-dist/seikika-report.js; do
    echo built >"crates/seikika-$file"
  done
  echo page >npm/ui/src/page.vue
  echo theme >npm/ui-kit/src/theme.css
  echo '{}' >npm/ui/tsconfig.json
  echo locked >pnpm-lock.yaml
  echo test >npm/ui-kit/grid.test.mjs
  (cd npm/ui && node ../../scripts/embedded-sources.mjs ui ui-kit)
}

@test "a UI build is current until a source, a setting or a dependency changes" {
  bash scripts/check-embedded-assets.sh
  echo changed >npm/ui-kit/grid.test.mjs
  bash scripts/check-embedded-assets.sh

  for file in npm/ui-kit/src/theme.css npm/ui/tsconfig.json pnpm-lock.yaml; do
    cp "$file" kept
    echo changed >"$file"
    run bash scripts/check-embedded-assets.sh
    [ "$status" -eq 1 ]
    [[ "$output" == *"run mise run build."*"$file: FAILED"* ]]
    cp kept "$file"
  done
  bash scripts/check-embedded-assets.sh
}

@test "a UI build without a record is accepted, a missing one is not" {
  rm npm/ui/.embedded-sources
  bash scripts/check-embedded-assets.sh
  rm crates/seikika-api/ui-dist/index.html
  run bash scripts/check-embedded-assets.sh
  [ "$status" -eq 1 ]
  [[ "$output" == *"Missing or empty embedded asset: crates/seikika-api/ui-dist/index.html"* ]]
}

@test "a materialized site report cannot stand in for the Rust client template" {
  rm crates/seikika-cli/report-dist/embedded.js
  run bash scripts/check-embedded-assets.sh
  [ "$status" -eq 1 ]
  [[ "$output" == *"Missing or empty embedded asset: crates/seikika-cli/report-dist/embedded.js"* ]]
}

@test "an extension portal needs complete offline templates" {
  echo 'pub static REPORT_BODY: &str = "";' >crates/seikika-api/ui-dist/assets.rs
  bash scripts/check-embedded-assets.sh
  for file in embedded.js embedded.html; do
    echo placeholder >"crates/seikika-cli/report-dist/$file"
    run bash scripts/check-embedded-assets.sh
    [ "$status" -eq 1 ]
    [[ "$output" == *"Incompatible portal and report builds"* ]]
    echo built >"crates/seikika-cli/report-dist/$file"
  done
}
