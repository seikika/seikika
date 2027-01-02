#!/usr/bin/env bats
# Run bats tests/shell/check-generated.bats from the checkout root with Bash and standard Unix
# tools. The suite exercises bash, cargo, git, node, npm, pnpm, python3, ruff. Exit 0 means
# every case passed. Inspect the named case on failure.

setup() {
  checkout="$BATS_TEST_TMPDIR/checkout"
  export SEIKIKA_BIN_DIR="$checkout/bin"
  mkdir -p "$checkout/scripts" "$checkout/node_modules" "$checkout/npm/site" "$SEIKIKA_BIN_DIR"
  cp "$BATS_TEST_DIRNAME/../../scripts/check-generated.sh" "$checkout/scripts/"
  printf '#!/bin/sh\n' >"$checkout/scripts/check-example-registrations.sh"
  chmod +x "$checkout/scripts/check-example-registrations.sh"
  git -C "$checkout" init -q
  for tool in cargo node; do
    printf '#!/bin/sh\nexit 0\n' >"$SEIKIKA_BIN_DIR/$tool"
  done
  cat >"$SEIKIKA_BIN_DIR/python3" <<'SH'
#!/bin/sh
if [ "$1" = scripts/clean-target.py ] && [ -n "${DISK_FULL:-}" ]; then
  echo 'clean-target: 1.0 GB free' >&2
  exit 1
fi
if [ "$2" = .seikika/distribution/collect.py ] && [ -n "${UNLISTED:-}" ]; then
  echo "$UNLISTED" >&2
  exit 1
fi
if [ "$1" = scripts/check-yaml.py ] && [ -n "${YAML_DIAGNOSTIC:-}" ]; then
  printf '%s\n' "$YAML_DIAGNOSTIC" >&2
  exit 3
fi
if [ "$1" = scripts/check-yaml.py ] && [ -n "${YAML_WRITE_DIAGNOSTIC:-}" ]; then
  [ "${2:-}" = --write ] || exit 1
  printf '%s\n' "$YAML_WRITE_DIAGNOSTIC" >&2
  exit 4
fi
SH
  cat >"$SEIKIKA_BIN_DIR/seikika" <<'SH'
#!/bin/sh
case " $* " in
  *' --ci '*) [ -z "${NEEDS_SEIKIKA:-}" ] || command -v seikika >&2 || exit 2 ;;
esac
case " $* " in
  *' --ci '*) printf '%s\n' "$RATCHET_DIAGNOSTIC" >&2; exit "${RATCHET_STATUS:-2}" ;;
esac
SH
  chmod +x "$SEIKIKA_BIN_DIR/"*
  export PATH="$SEIKIKA_BIN_DIR:$PATH"
}

@test "ratchet dependency failures name the bootstrap and PATH fix" {
  for missing in 'mise is not on PATH' 'PyYAML is needed'; do
    RATCHET_DIAGNOSTIC="error: connector maintainer-task-runner: $missing" run "$checkout/scripts/check-generated.sh"
    [ "$status" -eq 1 ]
    [[ "$output" == *"$missing"*'Put the pinned CI tools first on PATH'* ]]
    [[ "$output" == *'setup=$(scripts/self-report.sh --setup-only --print-env) && eval "$setup"'* ]]
  done
  RATCHET_DIAGNOSTIC=$'WARN  WRONG   tool ruff: wants 0.14.0, found "ruff 0.16.9"\nerror: connector maintainer-python: ruff failed' run "$checkout/scripts/check-generated.sh"
  [ "$status" -eq 1 ]
  [[ "$output" == *'ruff: wants 0.14.0'*'Put the pinned CI tools first on PATH'* ]]
}

@test "a ratchet regression keeps its verdict without a tool setup hint" {
  RATCHET_STATUS=1 RATCHET_DIAGNOSTIC='baseline: 1 regression(s)' run "$checkout/scripts/check-generated.sh"
  [ "$status" -eq 1 ]
  [[ "$output" == *'baseline: 1 regression(s)'* ]]
  [[ "$output" != *'Put the pinned CI tools first on PATH'* ]]
}

@test "a bundle that cannot be built is not called stale" {
  printf '#!/bin/sh\n[ "$1" != npm/scaffold-engine/build.mjs ] || { echo "$BUNDLE" >&2; exit 1; }\n' >"$SEIKIKA_BIN_DIR/node"
  BUNDLE="Error [ERR_MODULE_NOT_FOUND]: Cannot find package 'esbuild'" run "$checkout/scripts/check-generated.sh"
  [ "$status" -eq 1 ]
  [[ "$output" == *"FAIL    crates/seikika-scaffold/engine: "*"Cannot find package 'esbuild'"*'pnpm install --frozen-lockfile'* ]]
  [[ "$output" != *'STALE   crates/seikika-scaffold/engine'* ]]
  BUNDLE='stale in crates/seikika-scaffold/engine: engine.js.' run "$checkout/scripts/check-generated.sh"
  [[ "$output" == *'STALE   crates/seikika-scaffold/engine'* ]]
}

@test "a full disk stops the script before it builds" {
  printf '#!/bin/sh\necho "build attempted"\nexit 42\n' >"$SEIKIKA_BIN_DIR/cargo"

  DISK_FULL=1 run env -u SEIKIKA_BIN_DIR "$checkout/scripts/check-generated.sh"
  [ "$status" -eq 2 ]
  [[ "$output" == *'1.0 GB free'* ]]
  [[ "$output" != *'build attempted'* ]]
  run env -u SEIKIKA_BIN_DIR "$checkout/scripts/check-generated.sh"
  [[ "$output" == *'build attempted'* ]]
}

@test "a list that lacks an entry is named with what it lacks" {
  UNLISTED="missing ['seikika-new'], stale []" RATCHET_STATUS=0 run "$checkout/scripts/check-generated.sh"
  [ "$status" -eq 1 ]
  [[ "$output" == *'FAIL    npm/site/src/data/distribution.json'*"  missing ['seikika-new']"* ]]
  [[ "$output" == *'ok      npm/site/src/data/architecture.json'* ]]
  # With a borrowed build nothing is compiled.
  [[ "$output" == *'SKIPPED MCP and CLI consumer checks'* ]]
}

@test "missing tracked YAML is reported as an inventory error" {
  YAML_DIAGNOSTIC=$'check-yaml: tracked YAML files are missing; stage the deletion or rename:\n  old name.yaml' \
    RATCHET_STATUS=0 run "$checkout/scripts/check-generated.sh"
  [ "$status" -eq 1 ]
  [[ "$output" == *'FAIL    YAML file inventory'*'stage the deletion or rename:'*'old name.yaml'* ]]
  [[ "$output" != *'Put the pinned CI tools first on PATH'* ]]
}

@test "a YAML file the formatter would damage is a failure that names the file" {
  mkdir "$checkout/.seikika"
  YAML_WRITE_DIAGNOSTIC='  a.yaml: line 1, /b: str became int' \
    RATCHET_STATUS=0 run "$checkout/scripts/check-generated.sh" --write
  [ "$status" -eq 1 ]
  [[ "$output" == *'a.yaml: line 1'*'FAIL    YAML formatting'* ]]
  [[ "$output" != *'wrote   YAML formatting'* ]]
}

@test "the portal's checks find the seikika binary this script uses" {
  # As in a real checkout: the binary directory is not on the caller's PATH.
  mkdir "$BATS_TEST_TMPDIR/stubs"
  mv "$SEIKIKA_BIN_DIR/"{cargo,node,python3} "$BATS_TEST_TMPDIR/stubs/"
  run env PATH="$BATS_TEST_TMPDIR/stubs:/usr/bin:/bin" NEEDS_SEIKIKA=1 RATCHET_STATUS=1 \
    RATCHET_DIAGNOSTIC='verdict' "$checkout/scripts/check-generated.sh"
  [[ "$output" == *"$SEIKIKA_BIN_DIR/seikika"*'verdict'* ]]
}

@test "writing the baseline updates again until its own verdict settles, once" {
  cat >"$SEIKIKA_BIN_DIR/seikika" <<'SH'
#!/bin/sh
n=$(cat "$UPDATES" 2>/dev/null || echo 0)
case " $* " in
  *' --update '*) echo $((n + 1)) | tee "$UPDATES" >.seikika/results.json ;;
  *' --ci '*) [ "$n" -ge "$SETTLES_AFTER" ] || { echo 'baseline: no regressions, but it is out of date' >&2; exit 1; } ;;
esac
SH
  export UPDATES="$BATS_TEST_TMPDIR/updates"
  mkdir "$checkout/.seikika"
  for settles in 1 2; do
    rm -f "$UPDATES"
    echo recorded >"$checkout/.seikika/results.json"
    SETTLES_AFTER=$settles run "$checkout/scripts/check-generated.sh" --write
    [[ "$output" == *'wrote   .seikika/results.json'* ]]
    [ "$(cat "$UPDATES")" -eq "$settles" ]
  done
  rm -f "$UPDATES"
  echo recorded >"$checkout/.seikika/results.json"
  SETTLES_AFTER=9 run "$checkout/scripts/check-generated.sh" --write
  [ "$status" -eq 1 ]
  [[ "$output" == *'FAIL    ratchet: baseline: no regressions, but it is out of date (after updating .seikika/results.json)'* ]]
  [ "$(cat "$UPDATES")" -eq 2 ]
}

@test "writing the baseline names what changed and records no failure by itself" {
  cat >"$SEIKIKA_BIN_DIR/seikika" <<'SH'
#!/bin/sh
case " $* " in
  *' --update '*) echo updated >.seikika/results.json; printf '%s\n' "$CHANGES" ;;
esac
SH
  mkdir "$checkout/.seikika"
  echo recorded >"$checkout/.seikika/results.json"
  CHANGES='· changed crates · crate:x: tests-pass known again: fails' run "$checkout/scripts/check-generated.sh" --write
  [ "$status" -eq 1 ]
  [[ "$output" == *'FAIL    ratchet: .seikika/results.json is unchanged'*'crate:x: tests-pass known again: fails'* ]]
  [ "$(cat "$checkout/.seikika/results.json")" = recorded ]

  CHANGES=$'· changed crates · crate:y: new (gold)\n· changed crates · crate:x: level "gold" → "none"' \
    run "$checkout/scripts/check-generated.sh" --write
  [[ "$output" == *'wrote   .seikika/results.json'*'crate:x: level "gold" → "none"'* ]]
  [[ "$output" != *crate:y* ]]
  [ "$(cat "$checkout/.seikika/results.json")" = updated ]
}

@test "a failed first write or missing backup never falls through to a passing check" {
  mkdir "$checkout/.seikika"
  run "$checkout/scripts/check-generated.sh" --write
  [ "$status" -eq 1 ]
  [[ "$output" == *"could not back up"* ]]
  echo original >"$checkout/.seikika/results.json"
  cat >"$SEIKIKA_BIN_DIR/seikika" <<'SH'
#!/bin/sh
case " $* " in
  *' --update '*) echo 'cannot write baseline' >&2; exit 7 ;;
  *' --ci '*) exit 0 ;;
esac
SH
  run "$checkout/scripts/check-generated.sh" --write
  [ "$status" -eq 1 ]
  [[ "$output" == *"cannot write baseline"* ]]
  [ "$(cat "$checkout/.seikika/results.json")" = original ]
}

@test "heartbeat reaches stderr before a failed report exits" {
  export LOG="$BATS_TEST_TMPDIR/progress"
  cat >"$SEIKIKA_BIN_DIR/seikika" <<'SH'
#!/bin/sh
case " $* " in
  *' --ci '*)
    echo 'ordinary detail'
    echo 'seikika: still running connector test' >&2
    for _ in $(seq 1 100); do
      if grep -q 'still running connector test' "$LOG"; then
        echo 'baseline: intentional failure' >&2
        exit 1
      fi
      sleep 0.05
    done
    exit 2 ;;
esac
SH
  run bash -c '"$1" 2>"$LOG"' _ "$checkout/scripts/check-generated.sh"
  [ "$status" -eq 1 ]
  [[ "$output" == *"baseline: intentional failure"* ]]
  [[ "$output" != *"ordinary detail"* ]]
}
