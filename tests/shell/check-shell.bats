#!/usr/bin/env bats
# Run bats tests/shell/check-shell.bats from the checkout root with Bash and standard Unix
# tools. The suite exercises bash, diff, git, python3, shellcheck, shfmt. Exit 0 means every
# case passed. Inspect the named case on failure.

setup() {
  repo="$BATS_TEST_DIRNAME/../.."
  cd "$BATS_TEST_TMPDIR" || return
  git init -q work
  cd work || return
  mkdir -p scripts tests/shell
  cp "$repo/scripts/check-shell.py" scripts/
  git add scripts/check-shell.py
}

# Write a Bats file whose test body is "$1", then a command that keeps the test running.
bats_case() {
  printf '#!/usr/bin/env bats\n\n@test "case" {\n  %s\n  true\n}\n' "$1" >tests/shell/case.bats
  git add tests/shell/case.bats
}

@test "a bare ! in a Bats test fails the check with SC2314" {
  bats_case '! false'

  run python3 scripts/check-shell.py
  [ "$status" -eq 1 ]
  [[ "$output" == *"SC2314"* ]]
  [[ "$output" == *"tests/shell/case.bats"* ]]
}

@test "run ! passes the check" {
  bats_case 'run ! false'

  run python3 scripts/check-shell.py
  [ "$status" -eq 0 ]
  [ -z "$output" ]
}

@test "a badly formatted script fails with shfmt's diff" {
  printf '#!/usr/bin/env bash\nif true;then\necho hi\nfi\n' >scripts/messy.sh
  git add scripts/messy.sh

  run python3 scripts/check-shell.py
  [ "$status" -eq 1 ]
  [[ "$output" == *"scripts/messy.sh"* ]]
}

@test "no matching file is an error, not a pass" {
  run python3 scripts/check-shell.py
  [ "$status" -eq 1 ]
  [[ "$output" == *"no shell files match"* ]]
}

@test "a missing tool is named on stderr and fails the check" {
  bats_case 'run ! false'
  mkdir "$BATS_TEST_TMPDIR/bin"
  ln -s "$(command -v git)" "$(command -v python3)" "$BATS_TEST_TMPDIR/bin/"

  run env PATH="$BATS_TEST_TMPDIR/bin" python3 scripts/check-shell.py
  [ "$status" -eq 1 ]
  [[ "$output" == *"shellcheck is not on PATH"* ]]
  [[ "$output" == *"shfmt is not on PATH"* ]]
}
