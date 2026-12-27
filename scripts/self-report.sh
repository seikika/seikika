#!/usr/bin/env bash
# Score this repository against its own portal (.seikika) with every pinned tool installed: the one
# path the ratchet in ci.yml (job rust-self-portal), Pages (.github/workflows/pages.yml), the
# Cloudflare preview build (examples/cloudflare-containers/stage.sh) and a local preview
# (scripts/regen-site-report.sh) share. `mise run report:self -- ARGS` runs it.
#
# It installs the SHA-256-pinned tools from scripts/ci-tools.sh (mise among them, so the
# task-runner connector can list tasks, and Open Code Review for the review-coverage fitting),
# a venv with PyYAML for the task-runner and package-contract adapters, and the pinned Yamark
# used by check-generated.sh during setup-only. The venv also sees the base Python's packages.
# It installs zizmor, ruff and coverage.py from the portal's own pins (`seikika tools install
# --via pip`: mise, now on PATH, would win `auto`, and a distro Python refuses pip, PEP 668). Then
# `seikika doctor` fails the run if a tool is missing, so no rule turns `unknown`
# (D01M7YAXH89ZJQ7Q4HP77NMHBX8), and `seikika report .seikika` runs with the arguments given.
#
# Usage: scripts/self-report.sh [REPORT ARGUMENTS...]
#   e.g. scripts/self-report.sh --skip runner,github-actions --baseline .seikika/results.json
#        scripts/self-report.sh --setup-only   # install and check the tools, then stop; in GitHub
#                                              # Actions, later steps get them on PATH
#        setup=$(scripts/self-report.sh --setup-only --print-env) && eval "$setup"
#                                              # the same, then give this shell the tools: prints
#                                              # only `export` lines on stdout, the rest on stderr.
#                                              # If a tool cannot be installed it exits 1, but still
#                                              # prints the exports: eval "$setup" uses the others
# Environment:
#   SEIKIKA_BIN_DIR   the seikika binary and connectors to use (default: target/debug)
#   SEIKIKA_CI_TOOLS  where to install the pinned tools (default: $TMPDIR/seikika-ci-tools)
set -euo pipefail
repo_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
cd -- "$repo_dir"
bin_dir=$(cd -- "${SEIKIKA_BIN_DIR:-target/debug}" && pwd)
# The portal's Node jobs (sdk-docs, module-coupling, js-coverage) import TypeScript and the Vue
# and Astro compilers from the npm workspace. Without them the report ends in a connector error
# and no ratchet verdict (friction #447), so say what to run before installing anything.
if [[ "${1:-}" != --setup-only && ! -d node_modules ]]; then
  echo "self-report: the npm workspace has no node_modules; run \`pnpm install --frozen-lockfile\` first" >&2
  exit 2
fi
tools=${SEIKIKA_CI_TOOLS:-${TMPDIR:-/tmp}/seikika-ci-tools}

print_env=false
if [[ "${1:-}" == --setup-only && "${2:-}" == --print-env ]]; then
  # Keep stdout for the export lines alone, so the caller can eval it.
  print_env=true
  exec 3>&1 1>&2
fi
# With --print-env, a step that fails leaves the setup incomplete and the next one still runs, so
# one blocked download does not cost the shell every other tool (#819). Otherwise it ends the run.
incomplete=()
step() { # DESCRIPTION COMMAND...
  local what=$1 status=0
  shift
  "$@" || status=$?
  [[ $status -eq 0 ]] && return
  $print_env || exit "$status"
  incomplete+=("$what")
}
step "pinned tools" bash scripts/ci-tools.sh "$tools" actionlint vale scorecard osv-scanner rustsec-osv shellcheck shfmt bats mise ocr fga gofmt
tools=$(cd -- "$tools" && pwd)
# Kept when it exists: a caller may already run this venv's python3 (stage.sh after --setup-only).
[[ -x "$tools/python/bin/python3" ]] || step "the Python environment" python3 -m venv --system-site-packages "$tools/python"
step PyYAML "$tools/python/bin/python3" -m pip install -q --disable-pip-version-check --require-hashes -r scripts/requirements-report.txt
if [[ "${1:-}" == --setup-only ]]; then
  # Yamark has no --version. check-yaml.py verifies the executable against the package RECORD
  # visible to this interpreter, so install a local executable even if a system wheel is visible.
  yamark_options=()
  [[ -x "$tools/python/bin/yamark" ]] || yamark_options+=(--ignore-installed)
  step Yamark "$tools/python/bin/python3" -m pip install -q --disable-pip-version-check --require-hashes \
    "${yamark_options[@]}" -r scripts/requirements-yamark.txt
fi
export PATH="$bin_dir:$tools:$tools/python/bin:$PATH"
export OSV_SCANNER_LOCAL_DB_CACHE_DIRECTORY="$tools"
# As .github/actions/mise-tasks sets them: mise lists this checkout's tasks and installs nothing.
# The ceiling keeps mise from reading the mise.toml of a checkout this one is nested in (a
# worktree under .claude/worktrees/), which MISE_TRUSTED_CONFIG_PATHS does not trust (#468).
export MISE_OFFLINE=1 MISE_TASK_RUN_AUTO_INSTALL=false MISE_TRUSTED_CONFIG_PATHS="$repo_dir"
export MISE_CEILING_PATHS="${repo_dir%/*}"

# pip skips a package that the base Python has, and leaves no executable here. PATH can then find
# another version first, such as a ruff in ~/.local/bin.
pip_options=()
for tool in ruff zizmor coverage; do
  [[ -x "$tools/python/bin/$tool" ]] || pip_options=(PIP_IGNORE_INSTALLED=1)
done
step "the portal's own tools" env "${pip_options[@]}" seikika tools install .seikika --via pip
step "seikika doctor" seikika doctor .seikika
if [[ "${1:-}" == --setup-only ]]; then
  if [[ -n "${GITHUB_PATH:-}" && ${#incomplete[@]} -eq 0 ]]; then
    printf '%s\n' "$tools/python/bin" "$tools" "$bin_dir" >>"$GITHUB_PATH"
    printf 'OSV_SCANNER_LOCAL_DB_CACHE_DIRECTORY=%s\n' "$tools" >>"$GITHUB_ENV"
  fi
  if $print_env; then
    {
      # shellcheck disable=SC2016 # $PATH expands where the caller evals the line
      printf 'export PATH=%q:"$PATH"\n' "$bin_dir:$tools:$tools/python/bin"
      printf 'export OSV_SCANNER_LOCAL_DB_CACHE_DIRECTORY=%q\n' "$tools"
      printf 'export MISE_OFFLINE=1 MISE_TASK_RUN_AUTO_INSTALL=false MISE_TRUSTED_CONFIG_PATHS=%q\n' "$repo_dir"
      printf 'export MISE_CEILING_PATHS=%q\n' "$MISE_CEILING_PATHS"
    } >&3
    if [[ ${#incomplete[@]} -gt 0 ]]; then
      echo "self-report: the setup is incomplete; these steps failed (see above):" >&2
      printf '  %s\n' "${incomplete[@]}" >&2
      echo "self-report: to use what was installed anyway, run: eval \"\$setup\"" >&2
      exit 1
    fi
  fi
  exit 0
fi
seikika report .seikika "$@"
