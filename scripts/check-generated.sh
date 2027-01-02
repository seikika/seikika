#!/usr/bin/env bash
# Check the files CI regenerates and diffs, before pushing. Each check mirrors a step in
# .github/workflows/ci.yml or pages.yml; a mismatch there fails a job after the push.
#
#   scripts/check-generated.sh          check; exit 1 and list the stale files
#   scripts/check-generated.sh --write  regenerate them in place (review the diff before committing)
#
# Progress goes to stderr even on success. Exit 2 for usage or prerequisite
# failures, 1 for stale files or a failed report, and 0 for a clean check.
# An untracked .py, .yaml or .yml file also fails the check: the roster and the YAML check read
# only tracked files, as CI does, so stage a new file before relying on an `ok`.
#
# Builds target/debug/seikika and its connectors first (cargo build, a no-op when they are
# current), so a binary left from another branch or a merge cannot rewrite the generated files.
# With SEIKIKA_BIN_DIR set (as for scripts/self-report.sh), it uses the seikika binary and
# connectors there and builds nothing: for a worktree that shares a checkout's build (#499).
# With little disk left, it first removes the build outputs that an edit replaced, and stops if a
# build still cannot fit.
# Needs the embedded UI (pnpm build) and the pinned tools used by CI. After building the CLI,
# install those tools and put them on PATH in the current shell with:
#   setup=$(scripts/self-report.sh --setup-only --print-env) && eval "$setup"
set -euo pipefail
cd "$(dirname "$0")/.."

write=false
case "${1:-}" in
  --write) write=true ;;
  "") ;;
  *)
    echo "usage: $0 [--write]" >&2
    exit 2
    ;;
esac

if [[ -n "${SEIKIKA_BIN_DIR:-}" ]]; then
  bin_dir=$(cd -- "$SEIKIKA_BIN_DIR" 2>/dev/null && pwd) && [[ -x "$bin_dir/seikika" ]] || {
    echo "SEIKIKA_BIN_DIR=$SEIKIKA_BIN_DIR has no seikika binary; build one or unset it" >&2
    exit 2
  }
else
  bin_dir="$PWD/target/debug"
  # Before building, or Cargo runs out of space first and blames the linker (#525, #539, #911).
  python3 scripts/clean-target.py --when-low || exit 2
  cargo build --locked --quiet || {
    echo "cargo build failed; fix the build (pnpm build first on a fresh checkout), then rerun" >&2
    exit 2
  }
fi
seikika="$bin_dir/seikika"
export SEIKIKA_CONNECTORS_DIR="$bin_dir"
# The portal's language checks run `seikika` from PATH: give them the binary this script checks.
export PATH="$bin_dir:$PATH"
skip=(--skip "runner,github-actions")
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
stale=()

ci_tool_setup_hint() {
  echo 'Put the pinned CI tools first on PATH with the same setup CI uses:'
  echo '  setup=$(scripts/self-report.sh --setup-only --print-env) && eval "$setup"'
}

# A missing or wrong tool makes the ratchet fail minutes later for a reason that is not in the
# files. This asks first, which takes a second.
"$seikika" doctor .seikika >"$tmp/doctor" 2>&1 || {
  grep -E '^(MISSING|WRONG)|^ {10}' "$tmp/doctor" >&2 || cat "$tmp/doctor" >&2
  echo "Nothing was checked: the tools above are missing or have the wrong version." >&2
  echo "Run it with CI's tools: python3 scripts/ci-local.py exec -- $0${1:+ $1}" >&2
  ci_tool_setup_hint >&2
  exit 2
}

# A generated file: the command that prints it, and where it lives.
generated() {
  local file=$1
  shift
  "$@" >"$tmp/out" 2>"$tmp/err" || {
    cat "$tmp/err" >&2
    exit 2
  }
  if ! cmp -s "$tmp/out" "$file"; then
    if $write; then
      cp "$tmp/out" "$file"
      echo "wrote   $file"
    else
      stale+=("$file")
      echo "STALE   $file (regenerate: $*)"
    fi
  else
    echo "ok      $file"
  fi
}

# The standard comes from the manifest alone; `-o standard` runs no connectors.
generated .seikika/STANDARD.md "$seikika" report .seikika -o standard
generated .seikika/maintained-python.json python3 .seikika/maintained-python-inventory.py

# The first-party schema contracts live at the top level. Vendored schemas are nested.
core_schemas() {
  git ls-files -z -- ':(glob)crates/seikika-model/schema/*.schema.json' |
    jq -Rs '{subjects: split("\u0000") | map(select(length > 0) | "json-schema:" + .), tracked: {prefix: "json-schema:", include: ["crates/seikika-model/schema/*.schema.json"]}}'
}
generated .seikika/core-schemas.json core_schemas

# Backstage's template engine, bundled for the connector that runs templates.
if node npm/scaffold-engine/build.mjs --check >"$tmp/engine" 2>&1; then
  echo "ok      crates/seikika-scaffold/engine"
elif ! grep -q '^stale in' "$tmp/engine"; then
  # The build itself failed, so nothing is known about the files.
  stale+=("crates/seikika-scaffold/engine")
  echo "FAIL    crates/seikika-scaffold/engine: $(grep -m1 -i 'error' "$tmp/engine" || tail -1 "$tmp/engine")"
  echo "        After a change of pnpm-lock.yaml, run pnpm install --frozen-lockfile, then rerun"
elif $write; then
  node npm/scaffold-engine/build.mjs
  echo "wrote   crates/seikika-scaffold/engine"
else
  stale+=(crates/seikika-scaffold/engine)
  echo "STALE   crates/seikika-scaffold/engine (regenerate: node npm/scaffold-engine/build.mjs)"
fi

# Compiled skills and review rules: `--check` compares bytes; `--out-dir` rewrites the installed
# copy. A skill installs as DIR/NAME/SKILL.md, a review rule as DIR/NAME.md.
skill() {
  local recipe=$1 installed=$2 format=${3:-skill} out
  out=$(dirname "$installed")
  [ "$format" = skill ] && out=$(dirname "$out")
  if "$seikika" skills compile "$recipe" --format "$format" --check "$installed" >/dev/null 2>&1; then
    echo "ok      $installed"
  elif $write; then
    "$seikika" skills compile "$recipe" --format "$format" --out-dir "$out" >/dev/null
    echo "wrote   $installed"
  else
    stale+=("$installed")
    echo "STALE   $installed (regenerate: seikika skills compile $recipe --format $format --out-dir $out)"
  fi
}
skill .seikika/author-benchmark/recipe.json .agents/skills/author-benchmark/SKILL.md
skill .seikika/writing-skill.json .agents/skills/write-seikika-docs/SKILL.md
for domain in package schema shell; do
  skill ".seikika/edit-$domain/recipe.json" ".agents/skills/edit-seikika-$domain/SKILL.md"
done
# The checklists Open Code Review reads for shell, Rust and docs pages (.opencodereview/rule.json).
skill .seikika/edit-shell/recipe.json .opencodereview/rules/edit-seikika-shell.md review-rule
skill .seikika/edit-rust/recipe.json .opencodereview/rules/edit-seikika-rust.md review-rule
skill .seikika/writing-skill.json .opencodereview/rules/write-seikika-docs.md review-rule

# The site's CLI reference, fingerprinted against the binary's command tree (pages workflow).
if (cd npm/site && SEIKIKA_BIN="$seikika" node scripts/check-cli-docs.mjs >"$tmp/cli" 2>&1); then
  echo "ok      npm/site/src/data/cli-catalog.fingerprint.json"
elif $write; then
  (cd npm/site && SEIKIKA_BIN="$seikika" node scripts/check-cli-docs.mjs --write >/dev/null)
  echo "wrote   npm/site/src/data/cli-catalog.fingerprint.json"
else
  stale+=("npm/site/src/data/cli-catalog.fingerprint.json")
  echo "STALE   npm/site/src/data/cli-catalog.fingerprint.json (regenerate: pnpm --dir npm/site generate:cli-docs)"
fi

# Rust formatting, across the whole workspace as CI checks it (`-p` misses the other crates).
if cargo fmt --all --check >/dev/null 2>&1; then
  echo "ok      Rust formatting"
elif $write; then
  cargo fmt --all
  echo "wrote   Rust formatting"
else
  stale+=("Rust formatting")
  echo "STALE   Rust formatting (regenerate: cargo fmt --all)"
fi

# YAML formatting (D97): the files CI checks, with the yamark version CI pins (check-yaml.py
# exits 2 when the yamark on PATH is another version, whose output differs).
status=0
python3 scripts/check-yaml.py >"$tmp/yamark" 2>&1 || status=$?
if [ "$status" -eq 0 ]; then
  echo "ok      YAML formatting"
elif [ "$status" -eq 2 ]; then
  stale+=("yamark")
  echo "FAIL    yamark: $(grep '^check-yaml' "$tmp/yamark" || tail -1 "$tmp/yamark")"
  ci_tool_setup_hint
elif [ "$status" -eq 3 ]; then
  stale+=("tracked YAML files")
  echo "FAIL    YAML file inventory"
  cat "$tmp/yamark"
elif $write; then
  if python3 scripts/check-yaml.py --write >/dev/null; then
    echo "wrote   YAML formatting"
  else
    stale+=("YAML formatting")
    echo "FAIL    YAML formatting (check-yaml.py --write says why on stderr)"
  fi
else
  stale+=("YAML formatting")
  echo "STALE   YAML formatting (regenerate: python3 scripts/check-yaml.py --write)"
fi

# Lists a person keeps, which a new module, MCP tool, command, connector or published artifact must
# join. Other CI jobs check them, so this names the missing entry before a push (#908).
listed() {
  local list=$1
  shift
  if "$@" >"$tmp/listed" 2>&1; then
    echo "ok      $list"
  else
    stale+=("$list")
    echo "FAIL    $list (from: $*)"
    sed -e '/^ok /d' -e 's/^/  /' "$tmp/listed" | tail -60
  fi
}
listed "npm/site/src/data/architecture.json" node npm/site/scripts/architecture-data.mjs --check
listed "npm/site/src/data/distribution.json and its READMEs" python3 -B .seikika/distribution/collect.py --checkout
listed "example portals' connector kinds" scripts/check-example-registrations.sh
if [[ -n "${SEIKIKA_BIN_DIR:-}" ]]; then
  echo "SKIPPED MCP and CLI consumer checks: they compile tests, and SEIKIKA_BIN_DIR asks for no build"
else
  listed "MCP and CLI consumer checks in crates/seikika-serve/tests/mcp.rs" \
    env SEIKIKA_BIN="$seikika" cargo run --quiet --locked -p seikika-maintainer-facts --example execution -- user-contracts
fi

# Tool pins (mise run check:pins:portal): mise.toml's [tools] is the source of truth, so a pin
# elsewhere that disagrees is reported, never rewritten.
if python3 scripts/check-pins.py --seikika "$seikika" >"$tmp/pins" 2>&1; then
  echo "ok      tool pins"
else
  stale+=("tool pins")
  echo "FAIL    tool pins: change each site below to match mise.toml"
  sed 's/^/  /' "$tmp/pins"
fi

# The ratchet baseline (D66, D95): never hand-merged, only rewritten by the report. Its
# task-runner connector runs mise, set as scripts/self-report.sh sets it: this checkout's tasks
# only, even in a worktree nested in another checkout, and no installs (#468).
export MISE_OFFLINE=1 MISE_TASK_RUN_AUTO_INSTALL=false MISE_TRUSTED_CONFIG_PATHS="$PWD"
export MISE_CEILING_PATHS="${PWD%/*}"
show_regressions() {
  awk '/^✗/ { show = 1; print; next } show && /^ / { print; next } { show = 0 }' "$1"
}

baseline=(report .seikika "${skip[@]}" --baseline .seikika/results.json)
# Keep captured diagnostics for the decision below, but surface the CLI's
# heartbeat while a slow connector is still measuring. pipefail preserves failures.
run_baseline() {
  echo "running .seikika/results.json ($1, this can take several minutes)" >&2
  if [ "$1" = --ci ]; then : >"$2"; fi
  "$seikika" "${baseline[@]}" "$1" 2>&1 |
    tee -a "$2" | while IFS= read -r line; do
    case "$line" in
      "seikika: still running connector"*) echo "$line" >&2 ;;
    esac
  done
}
touch "$tmp/ratchet-started"
# Say so before the minutes of silence, in which a caller's time limit may stop this script.
echo "wait    .seikika/results.json: scoring the whole repository. Rust coverage and the SDK docs take minutes; the checks above have ended"
if [ ! -d node_modules ]; then
  # The portal's Node jobs need the npm workspace; without it the report has no verdict (#447).
  stale+=("ratchet")
  echo "FAIL    ratchet: the npm workspace has no node_modules: run pnpm install --frozen-lockfile, then rerun"
elif $write; then
  if ! cp .seikika/results.json "$tmp/before"; then
    echo "FAIL    ratchet: could not back up .seikika/results.json" >&2
    exit 1
  fi
  if ! run_baseline --update "$tmp/update"; then
    echo "FAIL    ratchet: baseline update failed" >&2
    cat "$tmp/update" >&2
    exit 1
  fi
  # One report both checks and rewrites the baseline, so --write does not run it twice.
  if cmp -s "$tmp/before" .seikika/results.json; then
    echo "ok      .seikika/results.json"
  # --update records a failure whose earlier outcome was unknown or skipped, because it cannot tell
  # that it is new. Recording one is a decision, so this script leaves it to the caller.
  elif grep -E '^· changed .*(known again: fails|no longer skipped; .* fails)' "$tmp/update" >"$tmp/failures"; then
    cp "$tmp/before" .seikika/results.json
    stale+=(".seikika/results.json")
    echo "FAIL    ratchet: .seikika/results.json is unchanged, because the update would record these failures:"
    sed 's/^· changed/       /' "$tmp/failures"
    echo "        Fix them, or record them on purpose: seikika ${baseline[*]} --update"
  # The portal also scores what the baseline says, such as whether a waiver is still needed, so an
  # update can change a score that it has just recorded. One more records that (#843).
  elif run_baseline --ci "$tmp/ratchet" || {
    run_baseline --update "$tmp/update" &&
      run_baseline --ci "$tmp/ratchet"
  }; then
    echo "wrote   .seikika/results.json"
    # Every other change of a known entity, which a diff of a file this long hides.
    grep '^· changed' "$tmp/update" | grep -vE ': (new \(|removed$|now skipped)' || true
    # A deleted file goes on purpose. A whole scorecard also goes when its tool reported nothing.
    grep -E '^· changed .*: (removed$|now skipped)' "$tmp/update" | sed 's/^· changed/        no longer scored:/' || true
  else
    stale+=("ratchet")
    echo "FAIL    ratchet: $(grep '^baseline' "$tmp/ratchet" || tail -1 "$tmp/ratchet") (after updating .seikika/results.json)"
    show_regressions "$tmp/ratchet"
  fi
elif run_baseline --ci "$tmp/ratchet"; then
  echo "ok      .seikika/results.json"
elif grep -q "out of date" "$tmp/ratchet"; then
  stale+=(".seikika/results.json")
  echo "STALE   .seikika/results.json (regenerate: seikika ${baseline[*]} --update)"
else
  # A regression or an unexplained unknown is never written: read its evidence instead.
  stale+=("ratchet")
  echo "FAIL    ratchet: $(grep '^baseline' "$tmp/ratchet" || tail -1 "$tmp/ratchet")"
  # Each rule that got worse, with the evidence lines indented under it.
  show_regressions "$tmp/ratchet"
  grep '^WARN  \(WRONG\|MISSING\)' "$tmp/ratchet" || true
  if grep -qE 'mise is not on PATH|PyYAML is needed|^WARN  (WRONG|MISSING) +tool ' "$tmp/ratchet"; then
    ci_tool_setup_hint
  fi
fi

# scripts/rust_coverage.py touches this file when it does not measure.
if [[ target/rust-coverage-reused -nt "$tmp/ratchet-started" ]]; then
  echo "note    Rust line coverage is that of the last run: nothing its tests read has changed since"
fi

# The Python roster and the YAML check read only the files Git tracks, as CI's checkout holds only
# those: an untracked script would pass here and fail there once committed (friction #449).
# A command substitution, not `< <(…)`, so that a git failure stops the script under errexit.
untracked=$(git ls-files --others --exclude-standard -- '*.py' '*.yaml' '*.yml')
while IFS= read -r file; do
  [ -n "$file" ] || continue
  stale+=("$file")
  echo "UNCHECKED $file is untracked: git add it (or remove it) and rerun"
done <<<"$untracked"

if [ ${#stale[@]} -gt 0 ]; then
  echo "${#stale[@]} to fix: --write regenerates the stale files (review the diff); a FAIL needs its evidence read" >&2
  exit 1
fi
