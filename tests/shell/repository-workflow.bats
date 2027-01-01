#!/usr/bin/env bats
# Run bats tests/shell/repository-workflow.bats from the checkout root with Bash and standard
# Unix tools. The suite exercises git. Exit 0 means every case passed. Inspect the named case on
# failure.

setup() {
  hooks="$BATS_TEST_DIRNAME/../../plugins/seikika-repository/skills/seikika-repository-workflow/assets"
  export SEIKIKA_HOOK_LOG="$BATS_TEST_TMPDIR/calls"
  mkdir "$BATS_TEST_TMPDIR/bin"
  export PATH="$BATS_TEST_TMPDIR/bin:$PATH"
  cat >"$BATS_TEST_TMPDIR/bin/seikika" <<'STUB'
#!/bin/sh
set -eu
printf '%s\n' "$*" >>"$SEIKIKA_HOOK_LOG"
case "$*" in
  *pre-commit) exit "${SEIKIKA_HOOK_TEST_STATUS:-0}" ;;
esac
test -f expected
test ! -e working-tree-only
STUB
  chmod +x "$BATS_TEST_TMPDIR/bin/seikika"
  cd "$BATS_TEST_TMPDIR" || return
  git init -q -b main repo
  cd repo || return
  git config user.name "Hook test"
  git config user.email "hooks@example.test"
  git config core.hooksPath "$hooks"
}

@test "pre-commit calls the staged plan and propagates a block" {
  export SEIKIKA_HOOK_TEST_STATUS=1
  run git commit --allow-empty -m blocked
  [ "$status" -eq 1 ]
  grep -Fx 'lifecycle plan --portal .seikika --at pre-commit' "$SEIKIKA_HOOK_LOG"
  run git rev-parse --verify HEAD
  [ "$status" -ne 0 ]
}

@test "pre-push checks multiple branch tips from their committed trees" {
  mkdir .seikika
  touch .seikika/results.json expected
  git add .seikika/results.json expected
  git commit -qm passing
  git branch second
  touch working-tree-only
  git init -q --bare ../remote
  run git push ../remote main second
  [ "$status" -eq 0 ]
  [ "$(grep -Fc 'lifecycle plan --portal .seikika --at pre-pr' "$SEIKIKA_HOOK_LOG")" -eq 2 ]
  [ "$(grep -Fc 'report .seikika --baseline .seikika/results.json' "$SEIKIKA_HOOK_LOG")" -eq 2 ]
  [ "$(git worktree list --porcelain | grep -c '^worktree ')" -eq 1 ]
}

@test "pre-push blocks a failing outgoing branch and clears its worktree" {
  mkdir .seikika
  touch .seikika/results.json expected
  git add .seikika/results.json expected
  git commit -qm passing
  git init -q --bare ../remote
  git push -q ../remote main
  before="$(git -C ../remote rev-parse main)"
  git rm -q expected
  git commit -qm failing
  touch expected
  run git push ../remote main
  [ "$status" -ne 0 ]
  [ "$(git -C ../remote rev-parse main)" = "$before" ]
  [ "$(git worktree list --porcelain | grep -c '^worktree ')" -eq 1 ]
}

@test "pre-push skips tags and branch deletion" {
  git commit --allow-empty -qm no-baseline
  git tag v1
  git init -q --bare ../remote
  git -C ../remote symbolic-ref HEAD refs/heads/trunk
  git -c core.hooksPath=/dev/null push -q ../remote main
  run git push ../remote v1 :main
  [ "$status" -eq 0 ]
  [ "$(wc -l <"$SEIKIKA_HOOK_LOG")" -eq 1 ]
}

@test "pre-push rejects a commit without a baseline" {
  git commit --allow-empty -qm no-baseline
  git init -q --bare ../remote
  run git push ../remote main
  [ "$status" -ne 0 ]
  [[ "$output" == *"Seikika baseline missing from outgoing commit"* ]]
  [ "$(git worktree list --porcelain | grep -c '^worktree ')" -eq 1 ]
}
